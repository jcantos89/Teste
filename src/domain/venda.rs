use std::collections::HashMap;

use chrono::{NaiveDate, NaiveDateTime};

use super::Id;
use super::dinheiro::Dinheiro;
use super::percentual::Percentual;
use super::quantidade::{CustoUnitario, Quantidade};
use crate::erro::ErroNumero;

enum_codigo! {
    FormaPagamento {
        Dinheiro => "dinheiro", "Dinheiro";
        Pix => "pix", "Pix";
        Debito => "debito", "Débito";
        Credito => "credito", "Crédito";
        Fiado => "fiado", "Fiado";
    }
}

enum_codigo! {
    Canal {
        Balcao => "balcao", "Balcão";
        Salao => "salao", "Salão";
        Delivery => "delivery", "Delivery";
    }
}

enum_codigo! {
    /// Quanto cobrar por uma pizza de mais de um sabor.
    RegraMeioAMeio {
        MaiorPreco => "maior_preco", "Preço do sabor mais caro";
        Media => "media", "Média dos sabores";
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatusVenda {
    Concluida,
    Cancelada { em: NaiveDateTime, motivo: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Venda {
    pub id: Id,
    pub data_hora: NaiveDateTime,
    pub canal: Canal,
    pub cliente_id: Option<Id>,
    pub forma_pagamento: FormaPagamento,
    pub desconto: Dinheiro,
    pub taxa_entrega: Dinheiro,
    pub total: Dinheiro,
    pub status: StatusVenda,
    pub itens: Vec<VendaItem>,
}

/// Nome, preço e custo ficam congelados no momento da venda.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VendaItem {
    pub produto_id: Id,
    pub descricao: String,
    pub quantidade: Quantidade,
    pub preco_unitario: Dinheiro,
    pub custo_unitario: CustoUnitario,
    /// Vazio quando o item tem um sabor só.
    pub sabores: Vec<Sabor>,
    /// Presente para o cliente: sai do estoque, mas não é cobrado.
    pub brinde: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sabor {
    pub produto_id: Id,
    pub fracao: Percentual,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecebimentoFiado {
    pub id: Id,
    pub venda_id: Id,
    pub data: NaiveDate,
    pub valor: Dinheiro,
    pub forma_pagamento: FormaPagamento,
}

impl Venda {
    /// "1× Pizza (Grande); 2× Refrigerante".
    pub fn itens_em_texto(&self) -> String {
        let itens: Vec<String> =
            self.itens.iter().map(|i| format!("{}× {}", i.quantidade.escrever(1), i.descricao)).collect();
        itens.join("; ")
    }

    pub fn cancelada(&self) -> bool {
        matches!(self.status, StatusVenda::Cancelada { .. })
    }
}

/// Venda fiada que ainda não foi totalmente paga.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FiadoEmAberto {
    pub venda: Venda,
    pub recebido: Dinheiro,
}

impl FiadoEmAberto {
    pub fn saldo(&self) -> Dinheiro {
        self.venda.total - self.recebido
    }
}

/// Compras de um cliente, sem contar as canceladas.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HistoricoCliente {
    pub pedidos: usize,
    pub total: Dinheiro,
    pub ultima: Option<NaiveDateTime>,
    /// Pedidos pagos dentro do período da regra de fidelidade.
    pub recentes: usize,
    pub ultimo_brinde: Option<NaiveDateTime>,
    /// Pedidos pagos depois do último brinde.
    pub desde_o_brinde: usize,
}

impl HistoricoCliente {
    pub fn ticket_medio(&self) -> Dinheiro {
        self.total.dividido_por(self.pedidos)
    }
}

/// Partes iguais que somam exatamente 100%.
pub fn dividir_sabores(produtos: &[Id]) -> Vec<Sabor> {
    let quantos = i64::try_from(produtos.len()).unwrap_or(i64::MAX).max(1);
    let cem = Percentual::CEM.centesimos();
    let sobra = cem % quantos;
    (0..)
        .zip(produtos)
        .map(|(i, &produto_id)| {
            let fracao = cem / quantos + i64::from(i < sobra);
            Sabor { produto_id, fracao: Percentual::de_centesimos(fracao) }
        })
        .collect()
}

/// Preço de uma pizza a partir do preço de cada sabor e sua fração.
pub fn preco_dos_sabores(
    sabores: &[(Dinheiro, Percentual)],
    regra: RegraMeioAMeio,
) -> Result<Dinheiro, ErroNumero> {
    match regra {
        RegraMeioAMeio::MaiorPreco => Ok(sabores.iter().map(|(preco, _)| *preco).max().unwrap_or_default()),
        RegraMeioAMeio::Media => sabores.iter().map(|(preco, fracao)| fracao.aplicar(*preco)).sum(),
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ResumoVendas {
    pub quantidade: usize,
    pub total: Dinheiro,
    pub ticket_medio: Dinheiro,
    /// Do mais para o menos vendido. Em pizzas divididas, cada sabor conta sua fração.
    pub mais_vendidos: Vec<(Id, Quantidade)>,
}

impl ResumoVendas {
    /// Vendas canceladas não contam.
    pub fn de(vendas: &[Venda]) -> Self {
        let validas: Vec<&Venda> = vendas.iter().filter(|v| !v.cancelada()).collect();
        let total: Dinheiro = validas.iter().map(|v| v.total).sum();
        let mut por_produto: HashMap<Id, i64> = HashMap::new();
        for item in validas.iter().flat_map(|v| &v.itens) {
            let milesimos = item.quantidade.milesimos();
            if item.sabores.is_empty() {
                *por_produto.entry(item.produto_id).or_default() += milesimos;
            }
            for sabor in &item.sabores {
                *por_produto.entry(sabor.produto_id).or_default() +=
                    milesimos * sabor.fracao.centesimos() / 10_000;
            }
        }
        let mut mais_vendidos: Vec<_> =
            por_produto.into_iter().map(|(id, m)| (id, Quantidade::de_milesimos(m))).collect();
        mais_vendidos.sort_by_key(|&(id, quantidade)| (std::cmp::Reverse(quantidade), id));
        Self {
            quantidade: validas.len(),
            total,
            ticket_medio: total.dividido_por(validas.len()),
            mais_vendidos,
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    const fn reais(centavos: i64) -> Dinheiro {
        Dinheiro::de_centavos(centavos)
    }

    #[test]
    fn fracoes_sempre_somam_cem_por_cento() {
        for quantos in 2..=4 {
            let sabores = dividir_sabores(&(1..=quantos).collect::<Vec<_>>());
            assert_eq!(sabores.iter().map(|s| s.fracao.centesimos()).sum::<i64>(), 10_000);
        }
    }

    #[test]
    fn meio_a_meio_cobra_o_mais_caro_ou_a_media() {
        let meio = Percentual::de_centesimos(5000);
        let sabores = [(reais(5000), meio), (reais(6001), meio)];
        assert_eq!(preco_dos_sabores(&sabores, RegraMeioAMeio::MaiorPreco), Ok(reais(6001)));
        assert_eq!(preco_dos_sabores(&sabores, RegraMeioAMeio::Media), Ok(reais(5501)));
    }

    fn venda(total: i64, status: StatusVenda, itens: Vec<VendaItem>) -> Venda {
        Venda {
            id: 1,
            data_hora: NaiveDateTime::default(),
            canal: Canal::Balcao,
            cliente_id: None,
            forma_pagamento: FormaPagamento::Pix,
            desconto: Dinheiro::ZERO,
            taxa_entrega: Dinheiro::ZERO,
            total: reais(total),
            status,
            itens,
        }
    }

    fn item(produto_id: Id, unidades: i64, sabores: &[Id]) -> VendaItem {
        VendaItem {
            produto_id,
            descricao: String::new(),
            quantidade: Quantidade::unidades(unidades),
            preco_unitario: Dinheiro::ZERO,
            custo_unitario: CustoUnitario::ZERO,
            sabores: dividir_sabores(sabores),
            brinde: false,
        }
    }

    #[test]
    fn resumo_ignora_canceladas_e_divide_sabores() {
        let cancelada = StatusVenda::Cancelada { em: NaiveDateTime::default(), motivo: String::new() };
        let vendas = [
            venda(5000, StatusVenda::Concluida, vec![item(1, 2, &[])]),
            venda(2501, StatusVenda::Concluida, vec![item(2, 5, &[2, 1])]),
            venda(9900, cancelada, vec![item(3, 50, &[])]),
        ];
        let resumo = ResumoVendas::de(&vendas);
        assert_eq!((resumo.quantidade, resumo.total, resumo.ticket_medio), (2, reais(7501), reais(3751)));
        let q = Quantidade::de_milesimos;
        assert_eq!(resumo.mais_vendidos, [(1, q(4500)), (2, q(2500))]);
        assert_eq!(ResumoVendas::de(&[]).ticket_medio, Dinheiro::ZERO);
    }
}
