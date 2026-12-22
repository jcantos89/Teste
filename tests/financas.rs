//! Caixa, impostos e relatórios sobre um banco de verdade.

mod comum;

use chrono::{Days, NaiveDate};
use comum::*;
use pizzaria_gestor::application::Aplicacao;
use pizzaria_gestor::application::relatorios::Relatorio;
use pizzaria_gestor::application::vendas::{ItemPedido, Pedido};
use pizzaria_gestor::domain::NOVO;
use pizzaria_gestor::domain::data::{primeiro_dia_do_mes, somar_meses};
use pizzaria_gestor::domain::despesa::Despesa;
use pizzaria_gestor::domain::dinheiro::Dinheiro;
use pizzaria_gestor::domain::financeiro::{fluxo_mensal, por_categoria};
use pizzaria_gestor::domain::imposto::{CodigoTributo, RegimeTributario, TributoConfig};
use pizzaria_gestor::domain::percentual::Percentual;
use pizzaria_gestor::domain::produto::{Componente, Produto};
use pizzaria_gestor::domain::receita::ReceitaManual;
use pizzaria_gestor::domain::venda::{Canal, FormaPagamento};

/// Pizza de R$ 50 que custa R$ 20, com uma venda no Pix e outra no fiado.
fn loja_com_vendas() -> Ambiente {
    let mut a = ambiente();
    let queijo = a.app.salvar_insumo(&insumo("Muçarela", 4000, kg(10))).unwrap();
    let pizza = Produto {
        preco_manual: true,
        preco_venda: reais(5000),
        ..produto("=Pizza", vec![(Componente::Insumo(queijo), 500)])
    };
    let pizza = a.app.salvar_produto(&pizza).unwrap();
    let ana = a.app.salvar_cliente(&cliente("Ana", "11987654321")).unwrap();
    for forma_pagamento in [FormaPagamento::Pix, FormaPagamento::Fiado] {
        a.app
            .registrar_venda(&Pedido {
                data_hora: None,
                canal: Canal::Balcao,
                cliente_id: Some(ana),
                forma_pagamento,
                desconto: Dinheiro::ZERO,
                taxa_entrega: Dinheiro::ZERO,
                itens: vec![ItemPedido { sabores: vec![pizza], unidades: 1, brinde: false }],
            })
            .unwrap();
    }
    a
}

fn receita(data: NaiveDate, valor: i64) -> ReceitaManual {
    ReceitaManual {
        id: NOVO,
        categoria_id: 1,
        data,
        descricao: "Festa".into(),
        valor: reais(valor),
        observacoes: String::new(),
    }
}

fn pagar_despesa(app: &mut Aplicacao, valor: i64) {
    let hoje = app.hoje();
    let d = Despesa {
        id: NOVO,
        categoria_id: 1,
        recorrente_id: None,
        descricao: "Aluguel".into(),
        valor: reais(valor),
        vencimento: hoje,
        pago_em: Some(hoje),
        observacoes: String::new(),
    };
    app.salvar_despesa(&d, None).unwrap();
}

#[test]
fn caixa_e_faturamento_tratam_o_fiado_de_formas_diferentes() {
    let mut a = loja_com_vendas();
    let hoje = a.app.hoje();
    a.app.salvar_receita(&receita(hoje, 30_000)).unwrap();
    pagar_despesa(&mut a.app, 10_000);

    let caixa = a.app.caixa(hoje, hoje).unwrap();
    let mes = fluxo_mensal(&caixa, hoje, 1)[0];
    assert_eq!((mes.receitas, mes.despesas), (reais(35_000), reais(10_000)));
    assert_eq!(por_categoria(&caixa, true)[0], ("Eventos".to_owned(), reais(30_000)));

    let desempenho = a.app.desempenho(hoje, hoje).unwrap();
    assert_eq!((desempenho.vendas, desempenho.custo), (reais(10_000), reais(4000)));
    assert_eq!(desempenho.margem_bruta(), Some(Percentual::de_centesimos(6000)));
    // Imposto incide sobre tudo o que foi vendido: R$ 400 × 4%.
    assert_eq!(a.app.impostos_do_mes(hoje).unwrap().total, reais(1600));
}

#[test]
fn receita_manual_e_validada_e_excluida() {
    let mut a = ambiente();
    let hoje = a.app.hoje();
    recusado(a.app.salvar_receita(&receita(hoje, 0)), "maior que zero");
    recusado(a.app.salvar_receita(&receita(hoje + Days::new(1), 100)), "futuro");
    a.app.salvar_receita(&receita(hoje, 100)).unwrap();
    let salva = a.app.receitas_do_mes(hoje).unwrap().remove(0);
    a.app.salvar_receita(&ReceitaManual { valor: reais(200), ..salva.clone() }).unwrap();
    assert_eq!(a.app.receitas_do_mes(hoje).unwrap()[0].valor, reais(200));
    a.app.excluir_receita(&salva).unwrap();
    assert!(a.app.receitas_do_mes(hoje).unwrap().is_empty());
}

#[test]
fn nova_aliquota_nao_muda_os_meses_anteriores() {
    let mut a = loja_com_vendas();
    let hoje = a.app.hoje();
    let das = a.app.tributos().unwrap().remove(0);
    let proximo = somar_meses(hoje, 1, 1);
    let nova = |inicio, aliquota| TributoConfig {
        aliquota: Some(Percentual::de_centesimos(aliquota)),
        vigencia_inicio: inicio,
        ..das.clone()
    };
    a.app.salvar_tributo(&nova(proximo + Days::new(14), 600)).unwrap();
    assert_eq!(a.app.tributos().unwrap().len(), 2);
    assert_eq!(a.app.impostos_do_mes(hoje).unwrap().total, reais(400));
    let futura = a.app.tributos_do_mes(proximo).unwrap();
    assert_eq!((futura.len(), futura[0].aliquota), (1, Some(Percentual::de_centesimos(600))));
    assert_eq!(futura[0].vigencia_inicio, proximo);

    // Mesma data de início: apenas corrige, sem mexer no fim da vigência.
    a.app.salvar_tributo(&nova(das.vigencia_inicio, 500)).unwrap();
    assert_eq!(a.app.tributos().unwrap().len(), 2);
    assert_eq!(a.app.impostos_do_mes(hoje).unwrap().total, reais(500));
    recusado(a.app.salvar_tributo(&nova(somar_meses(hoje, 5, 1), 700)), "dentro do período");
    recusado(a.app.salvar_tributo(&nova(das.vigencia_inicio, 10_001)), "entre 0% e 100%");
}

#[test]
fn em_2027_cbs_e_ibs_substituem_pis_e_cofins() {
    let a = ambiente();
    a.app.salvar_regime(RegimeTributario::LucroPresumido).unwrap();
    let codigos = |data: &str| -> Vec<_> {
        a.app.tributos_do_mes(data.parse().unwrap()).unwrap().into_iter().map(|t| t.codigo).collect()
    };
    use CodigoTributo::*;
    assert_eq!(codigos("2026-12-31"), [Iss, Icms, Pis, Cofins, Irpj, Csll]);
    assert_eq!(codigos("2027-01-10"), [Iss, Icms, Irpj, Csll, Cbs, Ibs]);
    assert!(a.app.impostos_do_mes("2027-01-01".parse().unwrap()).unwrap().incompleta());
}

#[test]
fn faturamento_de_12_meses_nao_inclui_o_mes_atual() {
    let mut a = loja_com_vendas();
    let hoje = a.app.hoje();
    a.app.salvar_receita(&receita(somar_meses(hoje, -12, 1), 100)).unwrap();
    a.app.salvar_receita(&receita(somar_meses(hoje, -13, 28), 1000)).unwrap();
    assert_eq!(a.app.faturamento_12_meses(hoje).unwrap(), reais(100));
}

#[test]
fn exporta_planilhas_e_pdf() {
    let mut a = loja_com_vendas();
    pagar_despesa(&mut a.app, 10_000);
    a.app.salvar_estabelecimento("Pizzaria do Zé", "11222333000181").unwrap();
    recusado(a.app.salvar_estabelecimento("Zé", "11222333000182"), "CNPJ");
    let hoje = a.app.hoje();
    let pasta = a._raiz.path().to_owned();
    let exportar = |tipo: Relatorio| {
        let arquivo = pasta.join(tipo.codigo());
        let linhas = a.app.exportar(tipo, primeiro_dia_do_mes(hoje), hoje, &arquivo).unwrap();
        (linhas, std::fs::read_to_string(arquivo).unwrap())
    };
    let (linhas, vendas) = exportar(Relatorio::Vendas);
    assert_eq!(linhas, 2);
    assert!(vendas.contains(";Ana;Balcão;Fiado;1× =Pizza;0,00;0,00;50,00;20,00;Concluída\r\n"), "{vendas}");
    assert!(exportar(Relatorio::Despesas).1.contains(";Aluguel;Aluguel;100,00;"));
    assert!(exportar(Relatorio::Insumos).1.contains("Muçarela;"));
    assert!(exportar(Relatorio::Clientes).1.contains("Ana;(11) 98765-4321;;;;;Não;2;100,00;50,00;"));

    let pdf = pasta.join("mes.pdf");
    a.app.relatorio_do_mes(hoje, &pdf).unwrap();
    assert!(std::fs::read(&pdf).unwrap().starts_with(b"%PDF-"));
    let erro = a.app.relatorio_do_mes(hoje, &pasta.join("nao/existe.pdf")).unwrap_err();
    assert!(erro.to_string().contains("aberto em outro programa"));
}

#[test]
fn painel_reune_os_numeros_do_mes() {
    let mut a = loja_com_vendas();
    pagar_despesa(&mut a.app, 3_000);
    let p = a.app.painel(30).unwrap();
    let hoje = a.app.hoje();
    assert!(!p.vazio);
    // O fiado conta como venda, mas não como dinheiro recebido.
    assert_eq!(
        (p.desempenho.vendas, p.mes.receitas, p.mes.resultado()),
        (reais(10_000), reais(5_000), reais(2_000))
    );
    assert_eq!((p.pedidos, p.ticket_medio, p.impostos), (2, reais(5_000), reais(400)));
    assert_eq!((p.dias.len(), p.meses.len()), (30, 12));
    assert_eq!(p.dias.last().unwrap().inicio, hoje);
    assert_eq!(p.vendas_por_categoria, [("Pizzas".to_owned(), reais(10_000))]);
    assert_eq!(p.despesas_por_categoria, [("Aluguel".to_owned(), reais(3_000))]);
    assert_eq!((p.melhores_dias.len(), p.melhores_dias[0].lucro), (1, reais(6_000)));
    assert_eq!(p.mapa.maximo(), 2);
    assert!(p.observacoes.iter().any(|o| o.texto.contains("R$ 50,00 a receber no fiado")));
    assert!(ambiente().app.painel(90).unwrap().vazio);
}

#[test]
fn percentual_unico_corrige_tudo_ou_so_daqui_em_diante() {
    let mut a = loja_com_vendas(); // R$ 100,00 vendidos no mês
    let hoje = a.app.hoje();
    let passado = somar_meses(hoje, -1, 1);
    a.app.salvar_receita(&receita(passado, 100_000)).unwrap();
    let p = Percentual::de_centesimos;
    let totais = |app: &pizzaria_gestor::application::Aplicacao| {
        [passado, hoje].map(|m| app.impostos_do_mes(m).unwrap().total)
    };
    assert_eq!(totais(&a.app), [reais(4_000), reais(400)]);
    a.app.salvar_percentual_unico(p(650), false).unwrap();
    assert_eq!(totais(&a.app), [reais(6_500), reais(650)]);
    a.app.salvar_percentual_unico(p(800), true).unwrap();
    assert_eq!(totais(&a.app), [reais(6_500), reais(800)]);
    // Corrigir de novo no mesmo mês não cria outro período.
    a.app.salvar_percentual_unico(p(900), true).unwrap();
    assert_eq!((totais(&a.app), a.app.tributos().unwrap().len()), ([reais(6_500), reais(900)], 2));
    recusado(a.app.salvar_percentual_unico(p(10_001), false), "entre 0% e 100%");
}
