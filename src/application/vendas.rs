use std::collections::{BTreeMap, HashMap};

use chrono::{Days, NaiveDate, NaiveDateTime};

use super::Aplicacao;
use super::produtos::ProdutoCalculado;
use crate::domain::dinheiro::Dinheiro;
use crate::domain::estoque::{MovimentoEstoque, OrigemMovimento, TipoMovimento};
use crate::domain::precificacao::TabelaDeCustos;
use crate::domain::produto::{CategoriaProduto, Componente, Produto, TipoProduto};
use crate::domain::quantidade::{CustoUnitario, Quantidade};
use crate::domain::venda::{
    Canal, FiadoEmAberto, FormaPagamento, HistoricoCliente, RecebimentoFiado, RegraMeioAMeio, StatusVenda,
    Venda, VendaItem, dividir_sabores, preco_dos_sabores,
};
use crate::domain::{Id, NOVO};
use crate::erro::{Resultado, invalido};
use crate::infrastructure::repositorios::venda::Filtro;
use crate::infrastructure::repositorios::{insumo, log, movimento, venda as repositorio};

pub const MAXIMO_DE_SABORES: usize = 4;

/// Item do carrinho. Um produto comum tem um único "sabor".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemPedido {
    pub sabores: Vec<Id>,
    pub unidades: i64,
    pub brinde: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pedido {
    /// `None` = agora.
    pub data_hora: Option<NaiveDateTime>,
    pub canal: Canal,
    pub cliente_id: Option<Id>,
    pub forma_pagamento: FormaPagamento,
    pub desconto: Dinheiro,
    pub taxa_entrega: Dinheiro,
    pub itens: Vec<ItemPedido>,
}

/// O que está à venda e como cobrar.
#[derive(Debug, Clone)]
pub struct Cardapio {
    pub produtos: Vec<ProdutoCalculado>,
    pub categorias: Vec<CategoriaProduto>,
    pub regra: RegraMeioAMeio,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VendaRegistrada {
    pub id: Id,
    pub total: Dinheiro,
    /// Insumos que chegaram ao estoque mínimo com esta venda.
    pub estoque_baixo: Vec<String>,
}

impl Cardapio {
    pub fn produto(&self, id: Id) -> Option<&ProdutoCalculado> {
        self.produtos.iter().find(|p| p.produto.id == id)
    }

    fn e_pizza(&self, p: &Produto) -> bool {
        self.categorias.iter().any(|c| c.id == p.categoria_id && c.tipo == TipoProduto::Pizza)
    }

    /// Pizzas do mesmo tamanho que ainda podem entrar no item.
    pub fn sabores_possiveis(&self, item: &ItemPedido) -> Vec<&ProdutoCalculado> {
        let Some(primeiro) = item.sabores.first().and_then(|id| self.produto(*id)) else { return Vec::new() };
        if item.brinde || !self.e_pizza(&primeiro.produto) || item.sabores.len() >= MAXIMO_DE_SABORES {
            return Vec::new();
        }
        self.produtos
            .iter()
            .filter(|p| p.produto.ativo && p.produto.preco_venda > Dinheiro::ZERO && self.e_pizza(&p.produto))
            .filter(|p| {
                p.produto.tamanho == primeiro.produto.tamanho && !item.sabores.contains(&p.produto.id)
            })
            .collect()
    }

    /// Monta o item com nome, preço e custo de agora.
    pub fn montar_item(&self, item: &ItemPedido) -> Resultado<VendaItem> {
        let mut produtos = Vec::with_capacity(item.sabores.len());
        for id in &item.sabores {
            match self.produto(*id) {
                Some(p) if p.produto.ativo => produtos.push(p),
                _ => return invalido("Um dos produtos não está mais disponível. Remova-o do pedido."),
            }
        }
        let Some(primeiro) = produtos.first() else { return invalido("Escolha um produto.") };
        if item.unidades <= 0 {
            return invalido("A quantidade deve ser maior que zero.");
        }
        let quantidade = Quantidade::unidades(item.unidades);
        if item.brinde {
            return Ok(VendaItem {
                produto_id: primeiro.produto.id,
                descricao: format!("{} (brinde)", primeiro.produto.nome_completo()),
                quantidade,
                preco_unitario: Dinheiro::ZERO,
                custo_unitario: primeiro.custo,
                sabores: Vec::new(),
                brinde: true,
            });
        }
        if let Some(sem_preco) = produtos.iter().find(|p| p.produto.preco_venda <= Dinheiro::ZERO) {
            return invalido(format!("{} está sem preço de venda.", sem_preco.produto.nome_completo()));
        }
        if produtos.len() == 1 {
            return Ok(VendaItem {
                produto_id: primeiro.produto.id,
                descricao: primeiro.produto.nome_completo(),
                quantidade,
                preco_unitario: primeiro.produto.preco_venda,
                custo_unitario: primeiro.custo,
                sabores: Vec::new(),
                brinde: false,
            });
        }

        let combinam = produtos.len() <= MAXIMO_DE_SABORES
            && produtos
                .iter()
                .all(|p| self.e_pizza(&p.produto) && p.produto.tamanho == primeiro.produto.tamanho)
            && (1..produtos.len()).all(|i| !item.sabores[..i].contains(&item.sabores[i]));
        if !combinam {
            return invalido("Só dá para dividir pizzas diferentes do mesmo tamanho, em até 4 sabores.");
        }
        let sabores = dividir_sabores(&item.sabores);
        let precos: Vec<_> =
            produtos.iter().zip(&sabores).map(|(p, s)| (p.produto.preco_venda, s.fracao)).collect();
        let custo = produtos
            .iter()
            .zip(&sabores)
            .map(|(p, s)| i128::from(p.custo.milionesimos()) * i128::from(s.fracao.centesimos()))
            .sum::<i128>()
            / 10_000;
        let nomes: Vec<&str> = produtos.iter().map(|p| p.produto.nome.as_str()).collect();
        let tipo =
            if nomes.len() == 2 { "Meio a meio".to_owned() } else { format!("{} sabores", nomes.len()) };
        let tamanho = match primeiro.produto.tamanho.as_str() {
            "" => String::new(),
            t => format!(" ({t})"),
        };
        Ok(VendaItem {
            produto_id: primeiro.produto.id,
            descricao: format!("{tipo}{tamanho}: {}", nomes.join(" / ")),
            quantidade,
            preco_unitario: preco_dos_sabores(&precos, self.regra)?,
            custo_unitario: CustoUnitario::de_milionesimos(i64::try_from(custo).unwrap_or(i64::MAX)),
            sabores,
            brinde: false,
        })
    }

    /// A taxa só vale para entregas.
    fn taxa_de_entrega(pedido: &Pedido) -> Dinheiro {
        if pedido.canal == Canal::Delivery { pedido.taxa_entrega } else { Dinheiro::ZERO }
    }

    /// Total do pedido ainda em digitação, sem as conferências de [`Self::montar_venda`].
    pub fn total(&self, pedido: &Pedido) -> Resultado<Dinheiro> {
        let itens: Vec<VendaItem> =
            pedido.itens.iter().map(|i| self.montar_item(i)).collect::<Resultado<_>>()?;
        Ok(Self::subtotal(&itens)? - pedido.desconto + Self::taxa_de_entrega(pedido))
    }

    /// Soma dos itens, antes de desconto e entrega.
    fn subtotal(itens: &[VendaItem]) -> Resultado<Dinheiro> {
        let valores: Result<Dinheiro, _> = itens.iter().map(|i| i.preco_unitario.vezes(i.quantidade)).sum();
        Ok(valores?)
    }

    /// Confere o pedido e calcula o total, sem gravar.
    pub fn montar_venda(&self, pedido: &Pedido, agora: NaiveDateTime) -> Resultado<Venda> {
        if pedido.itens.is_empty() {
            return invalido("Adicione pelo menos um produto.");
        }
        let itens: Vec<VendaItem> =
            pedido.itens.iter().map(|i| self.montar_item(i)).collect::<Resultado<_>>()?;
        let subtotal = Self::subtotal(&itens)?;
        if pedido.desconto < Dinheiro::ZERO || pedido.taxa_entrega < Dinheiro::ZERO {
            return invalido("Desconto e taxa de entrega não podem ser negativos.");
        }
        if pedido.desconto > subtotal {
            return invalido("O desconto não pode ser maior que o valor dos produtos.");
        }
        if pedido.forma_pagamento == FormaPagamento::Fiado && pedido.cliente_id.is_none() {
            return invalido("Para vender fiado, escolha o cliente.");
        }
        if pedido.cliente_id.is_none() && pedido.itens.iter().any(|i| i.brinde) {
            return invalido("Para dar um brinde, escolha o cliente.");
        }
        let data_hora = pedido.data_hora.unwrap_or(agora);
        if data_hora > agora {
            return invalido("A data da venda não pode ser no futuro.");
        }
        Ok(Venda {
            id: NOVO,
            data_hora,
            canal: pedido.canal,
            cliente_id: pedido.cliente_id,
            forma_pagamento: pedido.forma_pagamento,
            desconto: pedido.desconto,
            taxa_entrega: Self::taxa_de_entrega(pedido),
            total: subtotal - pedido.desconto + Self::taxa_de_entrega(pedido),
            status: StatusVenda::Concluida,
            itens,
        })
    }
}

fn consumo_da_venda(custos: &TabelaDeCustos, venda: &Venda) -> Resultado<BTreeMap<Id, Quantidade>> {
    let mut total = BTreeMap::new();
    for item in &venda.itens {
        if item.sabores.is_empty() {
            custos.consumo(Componente::Produto(item.produto_id), item.quantidade, &mut total)?;
        }
        for sabor in &item.sabores {
            let parte = item.quantidade.milesimos() * sabor.fracao.centesimos();
            // Em milésimos de unidade, 1/3 de pizza viraria 0,333; arredonda para o mais próximo.
            let parte = Quantidade::de_milesimos((parte + 5_000) / 10_000);
            custos.consumo(Componente::Produto(sabor.produto_id), parte, &mut total)?;
        }
    }
    Ok(total)
}

impl Aplicacao {
    pub fn cardapio(&self) -> Resultado<Cardapio> {
        Ok(Cardapio {
            produtos: self.produtos()?,
            categorias: self.categorias_produto()?,
            regra: self.regra_meio_a_meio()?,
        })
    }

    /// Grava a venda e baixa os insumos pela ficha técnica. A venda não é
    /// bloqueada por falta de estoque: o saldo pode ficar negativo até a contagem.
    pub fn registrar_venda(&mut self, pedido: &Pedido) -> Resultado<VendaRegistrada> {
        let venda = self.cardapio()?.montar_venda(pedido, self.agora())?;
        let consumo = consumo_da_venda(&self.tabela_de_custos()?, &venda)?;
        let tx = self.conexao.transaction()?;
        let id = repositorio::inserir(&tx, &venda)?;
        let mut estoque_baixo = Vec::new();
        for (insumo_id, quantidade) in consumo {
            if quantidade <= Quantidade::ZERO {
                continue;
            }
            let Some(antes) = insumo::buscar(&tx, insumo_id)? else { continue };
            movimento::registrar(
                &tx,
                &MovimentoEstoque {
                    id: NOVO,
                    insumo_id,
                    data_hora: venda.data_hora,
                    tipo: TipoMovimento::Saida,
                    quantidade: quantidade.negada(),
                    custo_unitario: antes.custo_medio,
                    origem: OrigemMovimento::Venda(id),
                    motivo: String::new(),
                },
            )?;
            let baixou = insumo::buscar(&tx, insumo_id)?.is_some_and(|depois| depois.estoque_baixo());
            if baixou && !antes.estoque_baixo() {
                estoque_baixo.push(antes.nome);
            }
        }
        tx.commit()?;
        Ok(VendaRegistrada { id, total: venda.total, estoque_baixo })
    }

    /// Devolve ao estoque exatamente o que a venda tirou, mesmo que a ficha tenha mudado.
    pub fn cancelar_venda(&mut self, id: Id, motivo: &str) -> Resultado<()> {
        let motivo = motivo.trim();
        if motivo.is_empty() {
            return invalido("Informe o motivo do cancelamento.");
        }
        let agora = self.agora();
        let tx = self.conexao.transaction()?;
        if !repositorio::cancelar(&tx, id, agora, motivo)? {
            return invalido("Esta venda já estava cancelada.");
        }
        for saida in movimento::da_venda(&tx, id)? {
            movimento::registrar(
                &tx,
                &MovimentoEstoque {
                    id: NOVO,
                    data_hora: agora,
                    tipo: TipoMovimento::Estorno,
                    quantidade: saida.quantidade.negada(),
                    motivo: "Venda cancelada".to_owned(),
                    ..saida
                },
            )?;
        }
        log::registrar(&tx, agora, "cancelar", "venda", id, motivo)?;
        tx.commit()?;
        Ok(())
    }

    /// Vendas do período, incluindo as duas datas e as canceladas.
    pub fn vendas(&self, de: NaiveDate, ate: NaiveDate) -> Resultado<Vec<Venda>> {
        repositorio::listar(&self.conexao, Filtro::Periodo { de, ate: dia_seguinte(ate) })
    }

    pub fn vendas_do_cliente(&self, cliente: Id) -> Resultado<Vec<Venda>> {
        repositorio::listar(&self.conexao, Filtro::Cliente(cliente))
    }

    pub fn historico_dos_clientes(&self) -> Resultado<HashMap<Id, HistoricoCliente>> {
        let dias = Days::new(self.regra_de_fidelidade()?.dias.into());
        let desde = self.hoje().checked_sub_days(dias).unwrap_or_default();
        repositorio::historico_por_cliente(&self.conexao, desde)
    }

    /// Fiados que ainda têm saldo, do mais antigo para o mais recente.
    pub fn fiados_em_aberto(&self) -> Resultado<Vec<FiadoEmAberto>> {
        let mut vendas = repositorio::listar(&self.conexao, Filtro::FiadoEmAberto)?;
        vendas.reverse();
        vendas
            .into_iter()
            .map(|venda| {
                Ok(FiadoEmAberto { recebido: repositorio::recebido(&self.conexao, venda.id)?, venda })
            })
            .collect()
    }

    pub fn receber_fiado(&mut self, recebimento: &RecebimentoFiado) -> Resultado<()> {
        let r = recebimento;
        if r.valor <= Dinheiro::ZERO {
            return invalido("Informe um valor maior que zero.");
        }
        if r.forma_pagamento == FormaPagamento::Fiado {
            return invalido("Escolha como o cliente pagou.");
        }
        let tx = self.conexao.transaction()?;
        let venda = repositorio::listar(&tx, Filtro::Venda(r.venda_id))?.into_iter().next();
        let Some(venda) = venda.filter(|v| !v.cancelada() && v.forma_pagamento == FormaPagamento::Fiado)
        else {
            return invalido("Esta venda não está mais em aberto.");
        };
        let saldo = venda.total - repositorio::recebido(&tx, venda.id)?;
        if r.valor > saldo {
            return invalido(format!("O valor é maior que o saldo, de {saldo}."));
        }
        if r.data < venda.data_hora.date() {
            return invalido("O recebimento não pode ser antes da venda.");
        }
        repositorio::inserir_recebimento(&tx, r)?;
        tx.commit()?;
        Ok(())
    }
}

pub(super) fn dia_seguinte(data: NaiveDate) -> NaiveDate {
    data.checked_add_days(Days::new(1)).unwrap_or(data)
}
