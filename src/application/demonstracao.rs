//! Pizzaria fictícia com 60 dias de movimento, para conhecer o programa.
//! Usa os mesmos casos de uso da interface, com o relógio adiantado dia a dia.

use std::fs;

use chrono::{Datelike, Days, NaiveDate, NaiveDateTime, NaiveTime, TimeDelta, Weekday};

use super::Aplicacao;
use super::vendas::{ItemPedido, Pedido};
use crate::config::{Pastas, criar_pasta};
use crate::domain::cliente::{Cliente, Tag};
use crate::domain::data::{primeiro_dia_do_mes, somar_meses};
use crate::domain::despesa::{Despesa, Frequencia};
use crate::domain::dinheiro::Dinheiro;
use crate::domain::estoque::LancamentoManual;
use crate::domain::funcionario::{Funcionario, PagamentoFuncionario, Vinculo};
use crate::domain::insumo::{Compra, CompraItem, FormaPagamentoCompra, Fornecedor, Insumo};
use crate::domain::percentual::Percentual;
use crate::domain::produto::{Componente, FichaItem, Produto};
use crate::domain::quantidade::{CustoUnitario, Quantidade, UnidadeExibicao};
use crate::domain::receita::ReceitaManual;
use crate::domain::venda::{Canal, FormaPagamento, RecebimentoFiado};
use crate::domain::{Id, NOVO};
use crate::erro::{ErroApp, Resultado};
use crate::infrastructure::repositorios::cadastro::Lista;
use crate::infrastructure::{conexao, copia};

pub const DIAS: u64 = 60;

// Ordem em que as migrações criam as categorias.
const MASSA: Id = 1;
const MOLHO: Id = 2;
const QUEIJO: Id = 3;
const RECHEIO: Id = 4;
const EMBALAGEM: Id = 5;
const BEBIDA: Id = 6;

use UnidadeExibicao::{Quilo, Unidade};

/// Nome, categoria, unidade, preço em centavos, estoque desejado e mínimo.
const INSUMOS: [(&str, Id, UnidadeExibicao, i64, i64, i64); 16] = [
    ("Farinha de trigo", MASSA, Quilo, 480, 80, 10),
    ("Fermento biológico", MASSA, Quilo, 3_800, 2, 0),
    ("Molho de tomate", MOLHO, Quilo, 950, 30, 4),
    ("Muçarela", QUEIJO, Quilo, 3_600, 65, 8),
    ("Catupiry", QUEIJO, Quilo, 3_400, 10, 1),
    ("Calabresa", RECHEIO, Quilo, 2_600, 14, 2),
    ("Presunto", RECHEIO, Quilo, 2_400, 8, 1),
    ("Frango desfiado", RECHEIO, Quilo, 2_800, 12, 1),
    ("Carne moída temperada", RECHEIO, Quilo, 3_200, 10, 1),
    ("Tomate", RECHEIO, Quilo, 700, 10, 1),
    ("Ovos", RECHEIO, Unidade, 70, 90, 12),
    ("Chocolate ao leite", RECHEIO, Quilo, 4_200, 8, 1),
    ("Caixa de pizza", EMBALAGEM, Unidade, 210, 260, 30),
    ("Refrigerante lata", BEBIDA, Unidade, 290, 150, 24),
    ("Refrigerante 2 L", BEBIDA, Unidade, 780, 70, 10),
    ("Água mineral", BEBIDA, Unidade, 120, 60, 12),
];

const PIZZA: Id = 1;
const ESFIHA: Id = 2;
const BEBIDAS: Id = 3;
const COMBO: Id = 5;

/// Nome, categoria, preço em centavos, popularidade e recheio
/// (posição em `INSUMOS`, em gramas ou unidades).
type ItemDoCardapio = (&'static str, Id, i64, u64, &'static [(usize, i64)]);
const PRODUTOS: [ItemDoCardapio; 16] = [
    ("Calabresa", PIZZA, 5_400, 20, &[(3, 200), (5, 220)]),
    ("Muçarela", PIZZA, 4_900, 14, &[(3, 320), (9, 60)]),
    ("Portuguesa", PIZZA, 6_200, 12, &[(3, 250), (6, 150), (10, 2), (9, 50)]),
    ("Frango com catupiry", PIZZA, 6_400, 14, &[(3, 150), (7, 220), (4, 120)]),
    ("Marguerita", PIZZA, 5_600, 7, &[(3, 300), (9, 120)]),
    ("Chocolate", PIZZA, 5_800, 4, &[(11, 280)]),
    ("Esfiha de carne", ESFIHA, 650, 9, &[(8, 45)]),
    ("Esfiha de queijo", ESFIHA, 700, 8, &[(3, 50)]),
    ("Esfiha de calabresa", ESFIHA, 700, 5, &[(5, 45), (3, 15)]),
    ("Esfiha de frango", ESFIHA, 700, 5, &[(7, 45)]),
    ("Esfiha de chocolate", ESFIHA, 800, 3, &[(11, 40)]),
    ("Refrigerante lata", BEBIDAS, 700, 14, &[(13, 1)]),
    ("Refrigerante 2 L", BEBIDAS, 1_600, 10, &[(14, 1)]),
    ("Água mineral", BEBIDAS, 450, 4, &[(15, 1)]),
    ("Combo família", COMBO, 11_900, 0, &[]),
    ("Combo casal", COMBO, 6_600, 0, &[]),
];

const CLIENTES: [(&str, &str); 12] = [
    ("Ana Beatriz Lima", "Centro"),
    ("Bruno Carvalho", "Vila Nova"),
    ("Camila Duarte", "Jardim das Flores"),
    ("Diego Fernandes", "Centro"),
    ("Eduarda Gomes", "Vila Nova"),
    ("Felipe Henrique", "Boa Vista"),
    ("Gabriela Ito", "Centro"),
    ("Hugo Martins", "Boa Vista"),
    ("Isabela Nunes", "Jardim das Flores"),
    ("João Pedro Rocha", "Centro"),
    ("Karina Souza", "Vila Nova"),
    ("Lucas Teixeira", "Boa Vista"),
];

const fn centavos(valor: i64) -> Dinheiro {
    Dinheiro::de_centavos(valor)
}

/// Números "aleatórios" que se repetem a cada execução.
struct Sorteio(u64);

impl Sorteio {
    fn ate(&mut self, limite: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % limite.max(1)
    }

    fn entre(&mut self, menor: i64, maior: i64) -> i64 {
        menor + i64::try_from(self.ate(u64::try_from(maior - menor + 1).unwrap_or(1))).unwrap_or(0)
    }

    fn chance(&mut self, em_cem: u64) -> bool {
        self.ate(100) < em_cem
    }

    /// Posição sorteada conforme o peso de cada opção.
    fn com_pesos(&mut self, pesos: &[u64]) -> usize {
        let mut resto = self.ate(pesos.iter().sum());
        for (i, peso) in pesos.iter().enumerate() {
            if resto < *peso {
                return i;
            }
            resto -= peso;
        }
        0
    }
}

struct Loja {
    insumos: Vec<Id>,
    fornecedores: Vec<Id>,
    produtos: Vec<Id>,
    clientes: Vec<Id>,
    funcionarios: Vec<Funcionario>,
}

impl Aplicacao {
    /// Abre a loja fictícia, criando-a no primeiro uso. Ela mora em uma pasta
    /// própria: os dados verdadeiros não são lidos nem alterados.
    pub fn iniciar_demonstracao(pastas: &Pastas) -> Resultado<Self> {
        let pastas = Pastas::em(&pastas.dados.join("demonstracao"));
        let definitivo = pastas.dados.join("pizzaria.db");
        if !definitivo.exists() {
            criar_pasta(&pastas.dados)?;
            // Outro nome até ficar pronto, para um fechamento no meio não deixar a loja pela metade.
            let rascunho = pastas.dados.join("preparando.db");
            let erro = |source| ErroApp::Arquivo { caminho: rascunho.clone(), source };
            copia::apagar_temporario(&rascunho).map_err(erro)?;
            let mut loja = Self::nova(conexao::abrir(&rascunho)?, rascunho.clone(), pastas.dados.clone());
            // São milhares de gravações descartáveis: não vale esperar o disco a cada uma.
            loja.conexao.pragma_update(None, "synchronous", "OFF")?;
            loja.preencher()?;
            drop(loja);
            fs::rename(&rascunho, &definitivo).map_err(erro)?;
            copia::apagar_temporario(&rascunho).map_err(erro)?;
        }
        let mut aplicacao = Self::iniciar(&pastas)?;
        aplicacao.demonstracao = true;
        Ok(aplicacao)
    }

    fn preencher(&mut self) -> Resultado<()> {
        let agora = self.agora();
        let hoje = agora.date();
        let inicio = hoje.checked_sub_days(Days::new(DIAS)).unwrap_or(hoje);
        let mut sorteio = Sorteio(2026);

        self.relogio = Some(as_horas(inicio, 9));
        self.salvar_estabelecimento("Pizzaria Demonstração", "")?;
        self.ligar_backup_automatico(false)?;
        let loja = self.cadastrar_loja(inicio)?;
        self.comprar(&loja, inicio, inicio, &mut sorteio)?;

        for dia in inicio.iter_days().take_while(|d| *d < hoje) {
            self.relogio = Some(as_horas(dia, 9));
            self.lancar_recorrentes(dia)?;
            self.pagar_contas(&loja, dia)?;
            if matches!(dia.weekday(), Weekday::Tue | Weekday::Fri) && dia != inicio {
                self.comprar(&loja, dia, inicio, &mut sorteio)?;
            }
            let pedidos = match dia.weekday() {
                Weekday::Mon => 0, // fechada
                Weekday::Tue | Weekday::Wed => sorteio.entre(8, 12),
                Weekday::Thu => sorteio.entre(11, 15),
                Weekday::Fri => sorteio.entre(20, 26),
                Weekday::Sat => sorteio.entre(23, 30),
                Weekday::Sun => sorteio.entre(16, 21),
            };
            let mut horarios: Vec<NaiveDateTime> = (0..pedidos)
                .map(|_| {
                    let hora = 18 + sorteio.com_pesos(&[10, 22, 30, 22, 12, 4]) as i64;
                    dia.and_time(NaiveTime::MIN) + TimeDelta::minutes(hora * 60 + sorteio.entre(0, 59))
                })
                .collect();
            horarios.sort_unstable();
            for horario in horarios {
                self.relogio = Some(horario);
                self.vender(&loja, &mut sorteio)?;
            }
        }

        // Hoje: alguns pedidos na última hora e um insumo que venceu.
        for atras in [55, 40, 25, 10] {
            let horario = agora - TimeDelta::minutes(atras);
            if horario.date() == hoje {
                self.relogio = Some(horario);
                self.vender(&loja, &mut sorteio)?;
            }
        }
        self.relogio = Some(agora);
        self.lancar_recorrentes(hoje)?;
        self.pagar_contas(&loja, hoje)?;
        if let Some(catupiry) = self.insumos()?.into_iter().find(|i| i.nome == "Catupiry") {
            let sobra = Quantidade::de_milesimos(catupiry.estoque_atual.milesimos() - 400_000);
            if sobra > Quantidade::ZERO {
                self.lancar_no_estoque(catupiry.id, LancamentoManual::Perda(sobra), "Vencido")?;
            }
        }
        self.relogio = None;
        Ok(())
    }

    fn cadastrar_loja(&mut self, inicio: NaiveDate) -> Resultado<Loja> {
        let mut fornecedores = Vec::new();
        for (nome, telefone) in
            [("Distribuidora Boa Massa", "1130000001"), ("Laticínios da Serra", "1130000002")]
        {
            fornecedores.push(self.salvar_fornecedor(&Fornecedor {
                id: NOVO,
                nome: nome.into(),
                telefone: telefone.into(),
                observacoes: String::new(),
                ativo: true,
            })?);
        }
        let mut insumos = Vec::new();
        for (nome, categoria_id, unidade, preco, _, minimo) in INSUMOS {
            let fator = unidade.fator_fixo().unwrap_or(1);
            insumos.push(self.salvar_insumo(&Insumo {
                id: NOVO,
                nome: nome.into(),
                categoria_id,
                unidade,
                fator_conversao: fator,
                custo_medio: CustoUnitario::de_preco(centavos(preco), fator).unwrap_or(CustoUnitario::ZERO),
                custo_ultima_compra: CustoUnitario::ZERO,
                estoque_atual: Quantidade::ZERO,
                estoque_minimo: Quantidade::unidades(minimo * fator),
                fornecedor_id: fornecedores.get(usize::from(categoria_id == QUEIJO)).copied(),
                ativo: true,
            })?);
        }
        let produtos = self.cadastrar_produtos(&insumos)?;

        let tags: Vec<Tag> =
            self.itens_da_lista(Lista::Tag)?.into_iter().map(|(id, nome)| Tag { id, nome }).collect();
        let mut clientes = Vec::new();
        for (i, (nome, bairro)) in (0_u32..).zip(CLIENTES) {
            clientes.push(self.salvar_cliente(&Cliente {
                id: NOVO,
                nome: nome.into(),
                telefone: format!("1190000{:04}", i + 1),
                endereco: format!("Rua das Palmeiras, {}", 100 + i * 37),
                bairro: bairro.into(),
                aniversario: NaiveDate::from_ymd_opt(1980 + i32::try_from(i).unwrap_or(0) * 2, 1 + i, 5 + i),
                observacoes: if i == 2 { "Sem cebola".into() } else { String::new() },
                ativo: true,
                fiel: false,
                tags: tags.iter().take(1).filter(|_| i < 3).cloned().collect(),
            })?);
        }

        let mut funcionarios = Vec::new();
        for (nome, funcao, salario, vinculo) in [
            ("Marcos Oliveira", "Pizzaiolo", 260_000, Vinculo::Clt),
            ("Patrícia Alves", "Atendente", 190_000, Vinculo::Clt),
            ("Rafael Dias", "Entregador", 120_000, Vinculo::Freelancer),
        ] {
            let mut f = Funcionario {
                id: NOVO,
                nome: nome.into(),
                funcao: funcao.into(),
                salario_base: centavos(salario),
                data_admissao: Some(somar_meses(inicio, -8, 1)),
                vinculo,
                ativo: true,
            };
            f.id = self.salvar_funcionario(&f)?;
            funcionarios.push(f);
        }

        // Categorias de despesa: 1 aluguel, 2 energia, 3 água, 4 internet, 5 gás, 8 marketing.
        for (categoria_id, descricao, valor, dia, frequencia) in [
            (1, "Aluguel do ponto", 320_000, 5, Frequencia::Mensal),
            (2, "Conta de energia", 98_000, 12, Frequencia::Mensal),
            (3, "Conta de água", 21_000, 15, Frequencia::Mensal),
            (4, "Internet", 12_000, 10, Frequencia::Mensal),
            (8, "Anúncios e panfletos", 35_000, 20, Frequencia::Mensal),
            (5, "Gás do forno", 24_000, 0, Frequencia::Semanal),
        ] {
            let vencimento = match frequencia {
                Frequencia::Semanal => inicio,
                Frequencia::Mensal if inicio.day() <= dia => somar_meses(inicio, 0, dia),
                Frequencia::Mensal => somar_meses(inicio, 1, dia),
            };
            let despesa = Despesa {
                id: NOVO,
                categoria_id,
                recorrente_id: None,
                descricao: descricao.into(),
                valor: centavos(valor),
                vencimento,
                pago_em: None,
                observacoes: String::new(),
            };
            self.salvar_despesa(&despesa, Some(frequencia))?;
        }
        Ok(Loja { insumos, fornecedores, produtos, clientes, funcionarios })
    }

    fn cadastrar_produtos(&mut self, insumos: &[Id]) -> Resultado<Vec<Id>> {
        let mut produtos: Vec<Id> = Vec::new();
        for (nome, categoria_id, preco, _, recheio) in PRODUTOS {
            let base: &[(usize, i64)] = match categoria_id {
                PIZZA if nome == "Chocolate" => &[(0, 300), (1, 5), (12, 1)],
                PIZZA => &[(0, 300), (1, 5), (2, 120), (12, 1)],
                ESFIHA => &[(0, 45), (1, 1)],
                _ => &[],
            };
            let item = |componente, quantidade| FichaItem {
                componente,
                quantidade: Quantidade::unidades(quantidade),
            };
            let mut ficha: Vec<FichaItem> =
                base.iter().chain(recheio).map(|&(i, q)| item(Componente::Insumo(insumos[i]), q)).collect();
            // Os combos levam produtos já cadastrados acima.
            let partes: &[(usize, i64)] = match nome {
                "Combo família" => &[(0, 1), (1, 1), (12, 1)],
                "Combo casal" => &[(4, 1), (11, 2)],
                _ => &[],
            };
            ficha.extend(partes.iter().map(|&(i, q)| item(Componente::Produto(produtos[i]), q)));
            produtos.push(self.salvar_produto(&Produto {
                id: NOVO,
                nome: nome.into(),
                categoria_id,
                tamanho: if categoria_id == PIZZA { "Grande".into() } else { String::new() },
                margem_desejada: Percentual::de_centesimos(6_000),
                preco_venda: centavos(preco),
                preco_manual: true,
                custo_revisado: CustoUnitario::ZERO,
                ativo: true,
                ficha,
            })?);
        }
        Ok(produtos)
    }

    /// Repõe o que está abaixo de 60% do estoque desejado, uma compra por fornecedor.
    fn comprar(&mut self, loja: &Loja, dia: NaiveDate, inicio: NaiveDate, s: &mut Sorteio) -> Resultado<()> {
        let mut compras = vec![Vec::new(); loja.fornecedores.len()];
        let estoque = self.insumos()?;
        for ((nome, categoria, unidade, preco, desejado, _), id) in INSUMOS.into_iter().zip(&loja.insumos) {
            let fator = unidade.fator_fixo().unwrap_or(1);
            let atual = estoque.iter().find(|i| i.id == *id).map_or(0, |i| i.estoque_atual.milesimos());
            if atual * 10 > desejado * fator * 1000 * 6 {
                continue;
            }
            let faltam = desejado - atual.max(0) / (fator * 1000);
            // A calabresa ficou mais cara no segundo mês, para haver preços a revisar.
            let subiu = nome == "Calabresa" && (dia - inicio).num_days() > 40;
            let preco = if subiu { preco * 118 / 100 } else { preco };
            let item = CompraItem {
                insumo_id: *id,
                quantidade: Quantidade::unidades(faltam * fator),
                valor_total: centavos(preco * faltam),
            };
            if let Some(compra) = compras.get_mut(usize::from(categoria == QUEIJO)) {
                compra.push(item);
            }
        }
        for (fornecedor, itens) in
            loja.fornecedores.iter().zip(compras).filter(|(_, itens)| !itens.is_empty())
        {
            let boleto = s.chance(30);
            let vencimento = if boleto { dia + Days::new(7) } else { dia };
            self.registrar_compra(&Compra {
                id: NOVO,
                data: dia,
                fornecedor_id: Some(*fornecedor),
                total: Dinheiro::ZERO,
                forma_pagamento: if boleto {
                    FormaPagamentoCompra::Boleto
                } else {
                    FormaPagamentoCompra::Pix
                },
                vencimento,
                pago_em: (!boleto).then_some(dia),
                cancelada_em: None,
                observacoes: String::new(),
                itens,
            })?;
        }
        Ok(())
    }

    /// Paga o que vence no dia, menos a conta de água, sempre com dez dias de atraso.
    fn pagar_contas(&mut self, loja: &Loja, dia: NaiveDate) -> Resultado<()> {
        for d in self.despesas_do_mes(dia)? {
            if d.vencimento == dia && d.pago_em.is_none() && d.descricao != "Conta de água" {
                self.definir_pagamento_despesa(d.id, Some(dia))?;
            }
            if d.pago_em.is_none() && d.vencimento + Days::new(10) == dia {
                self.definir_pagamento_despesa(d.id, Some(dia))?;
            }
        }
        for c in self.compras()?.iter().filter(|c| c.pago_em.is_none() && c.vencimento == dia) {
            self.definir_pagamento_compra(c.id, Some(dia))?;
        }
        if dia.day() == 5 {
            let competencia = somar_meses(dia, -1, 1);
            let encargos = self.encargos()?;
            for f in &loja.funcionarios {
                let e = encargos.calcular(f.vinculo, f.salario_base)?;
                self.registrar_pagamento(&PagamentoFuncionario {
                    id: NOVO,
                    funcionario_id: f.id,
                    competencia,
                    data: dia,
                    valor: f.salario_base,
                    fgts: e.fgts,
                    inss_patronal: e.inss_patronal,
                    provisao_13: e.provisao_13,
                })?;
            }
        }
        if dia.day() == 20 {
            // Categoria 9: impostos.
            let valor = self.impostos_do_mes(somar_meses(dia, -1, 1))?.total;
            if valor > Dinheiro::ZERO {
                let despesa = Despesa {
                    id: NOVO,
                    categoria_id: 9,
                    recorrente_id: None,
                    descricao: "DAS do Simples Nacional".into(),
                    valor,
                    vencimento: dia,
                    pago_em: Some(dia),
                    observacoes: String::new(),
                };
                self.salvar_despesa(&despesa, None)?;
            }
        }
        if dia.day() == 18 {
            self.salvar_receita(&ReceitaManual {
                id: NOVO,
                categoria_id: 1,
                data: dia,
                descricao: "Festa de aniversário".into(),
                valor: centavos(85_000),
                observacoes: String::new(),
            })?;
        }
        if dia == primeiro_dia_do_mes(dia) {
            self.receber_fiados(dia)?;
        }
        Ok(())
    }

    fn receber_fiados(&mut self, dia: NaiveDate) -> Resultado<()> {
        for fiado in self.fiados_em_aberto()? {
            self.receber_fiado(&RecebimentoFiado {
                id: NOVO,
                venda_id: fiado.venda.id,
                data: dia,
                valor: fiado.saldo(),
                forma_pagamento: FormaPagamento::Pix,
            })?;
        }
        Ok(())
    }

    fn vender(&mut self, loja: &Loja, s: &mut Sorteio) -> Resultado<()> {
        let populares: Vec<u64> = PRODUTOS.iter().map(|p| p.3).collect();
        let (pizzas, resto) = populares.split_at(6);
        let (esfihas, bebidas) = resto.split_at(5);
        let mut itens = Vec::new();
        match s.ate(100) {
            0..=9 => itens.push((vec![14 + usize::from(s.chance(60))], 1)),
            10..=29 => {
                for _ in 0..s.entre(1, 3) {
                    itens.push((vec![6 + s.com_pesos(esfihas)], s.entre(3, 6)));
                }
            }
            tipo => {
                let mut sabores = vec![s.com_pesos(pizzas)];
                let outro = s.com_pesos(pizzas);
                if tipo < 55 && !sabores.contains(&outro) {
                    sabores.push(outro);
                }
                itens.push((sabores, 1));
                if s.chance(20) {
                    itens.push((vec![s.com_pesos(pizzas)], 1));
                }
            }
        }
        if s.chance(55) {
            itens.push((vec![11 + s.com_pesos(&bebidas[..3])], s.entre(1, 2)));
        }

        let canal = [Canal::Delivery, Canal::Balcao, Canal::Salao][s.com_pesos(&[50, 30, 20])];
        let forma_pagamento = [
            FormaPagamento::Pix,
            FormaPagamento::Credito,
            FormaPagamento::Debito,
            FormaPagamento::Dinheiro,
            FormaPagamento::Fiado,
        ][s.com_pesos(&[42, 25, 16, 14, 3])];
        let com_cadastro = forma_pagamento == FormaPagamento::Fiado || s.chance(45);
        // Os primeiros da lista compram mais.
        let posicao = s.ate(12).min(s.ate(12)) as usize;
        let venda = self.registrar_venda(&Pedido {
            data_hora: None,
            canal,
            cliente_id: loja.clientes.get(posicao).copied().filter(|_| com_cadastro),
            forma_pagamento,
            desconto: if s.chance(4) { centavos(500) } else { Dinheiro::ZERO },
            taxa_entrega: centavos(800),
            itens: itens
                .into_iter()
                .map(|(produtos, unidades)| ItemPedido {
                    sabores: produtos.into_iter().map(|i| loja.produtos[i]).collect(),
                    unidades,
                    brinde: false,
                })
                .collect(),
        })?;
        if s.chance(1) {
            self.cancelar_venda(venda.id, "Cliente desistiu")?;
        }
        Ok(())
    }
}

fn as_horas(dia: NaiveDate, hora: i64) -> NaiveDateTime {
    dia.and_time(NaiveTime::MIN) + TimeDelta::hours(hora)
}
