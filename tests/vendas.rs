//! Venda, baixa de estoque, cancelamento e fiado.

mod comum;

use chrono::Days;
use comum::*;
use pizzaria_gestor::application::Aplicacao;
use pizzaria_gestor::application::cadastros::{Cadastro, Exclusao};
use pizzaria_gestor::application::vendas::{ItemPedido, Pedido};
use pizzaria_gestor::domain::dinheiro::Dinheiro;
use pizzaria_gestor::domain::estoque::{LancamentoManual, TipoMovimento};
use pizzaria_gestor::domain::insumo::Insumo;
use pizzaria_gestor::domain::produto::{Componente, Produto, TipoProduto};
use pizzaria_gestor::domain::quantidade::Quantidade;
use pizzaria_gestor::domain::venda::{Canal, FormaPagamento, RecebimentoFiado, RegraMeioAMeio, ResumoVendas};
use pizzaria_gestor::domain::{Id, NOVO};
use rusqlite::Connection;

/// Muçarela (10 kg), calabresa (10 kg), duas pizzas grandes e um refrigerante.
struct Loja {
    a: Ambiente,
    queijo: Id,
    calabresa: Id,
    pizza_queijo: Id,
    pizza_calabresa: Id,
    refrigerante: Id,
}

fn loja() -> Loja {
    let mut a = ambiente();
    let app = &mut a.app;
    let queijo = app.salvar_insumo(&insumo("Muçarela", 4000, kg(10))).unwrap();
    let calabresa = app.salvar_insumo(&insumo("Calabresa", 3000, kg(10))).unwrap();
    let com_preco = |nome: &str, categoria_id, tamanho: &str, preco, ficha| Produto {
        categoria_id,
        tamanho: tamanho.into(),
        preco_manual: true,
        preco_venda: reais(preco),
        ..produto(nome, ficha)
    };
    let pizza_queijo = app
        .salvar_produto(&com_preco("Muçarela", 1, "Grande", 5000, vec![(Componente::Insumo(queijo), 400)]))
        .unwrap();
    let ficha = vec![(Componente::Insumo(queijo), 200), (Componente::Insumo(calabresa), 200)];
    let pizza_calabresa = app.salvar_produto(&com_preco("Calabresa", 1, "Grande", 6000, ficha)).unwrap();
    let refrigerante = app.salvar_produto(&com_preco("Refrigerante", 3, "", 1200, vec![])).unwrap();
    Loja { a, queijo, calabresa, pizza_queijo, pizza_calabresa, refrigerante }
}

fn pedido(itens: &[(&[Id], i64)]) -> Pedido {
    Pedido {
        data_hora: None,
        canal: Canal::Balcao,
        cliente_id: None,
        forma_pagamento: FormaPagamento::Pix,
        desconto: Dinheiro::ZERO,
        taxa_entrega: Dinheiro::ZERO,
        itens: itens
            .iter()
            .map(|&(s, unidades)| ItemPedido { sabores: s.to_vec(), unidades, brinde: false })
            .collect(),
    }
}

fn estoque(app: &Aplicacao, id: Id) -> i64 {
    app.insumos().unwrap().iter().find(|i| i.id == id).unwrap().estoque_atual.milesimos() / 1000
}

fn saldo_do_caixa(a: &Ambiente) -> i64 {
    let c = Connection::open(a.app.caminho_banco()).unwrap();
    c.query_row("SELECT coalesce(sum(valor), 0) FROM v_fluxo_caixa WHERE tipo = 'entrada'", [], |l| l.get(0))
        .unwrap()
}

#[test]
fn venda_baixa_o_estoque_e_cancelar_devolve_mesmo_com_ficha_alterada() {
    let Loja { mut a, queijo, calabresa, pizza_queijo, pizza_calabresa, refrigerante } = loja();
    let p = Pedido {
        canal: Canal::Delivery,
        desconto: reais(500),
        taxa_entrega: reais(800),
        ..pedido(&[(&[pizza_queijo], 2), (&[pizza_calabresa], 1), (&[refrigerante], 1)])
    };
    let venda = a.app.registrar_venda(&p).unwrap();
    assert_eq!(venda.total, reais(10_000 + 6000 + 1200 - 500 + 800));
    assert_eq!((estoque(&a.app, queijo), estoque(&a.app, calabresa)), (9000, 9800));
    assert_eq!(saldo_do_caixa(&a), 17_500);

    let mut mudou =
        a.app.produtos().unwrap().into_iter().find(|p| p.produto.id == pizza_queijo).unwrap().produto;
    mudou.ficha.clear();
    a.app.salvar_produto(&mudou).unwrap();
    recusado(a.app.cancelar_venda(venda.id, " "), "motivo");
    a.app.cancelar_venda(venda.id, "Cliente desistiu").unwrap();
    assert_eq!((estoque(&a.app, queijo), estoque(&a.app, calabresa)), (10_000, 10_000));
    assert_eq!(saldo_do_caixa(&a), 0);
    recusado(a.app.cancelar_venda(venda.id, "de novo"), "já estava cancelada");
    assert_eq!(estoque(&a.app, queijo), 10_000);
}

#[test]
fn meio_a_meio_cobra_pela_regra_e_baixa_metade_de_cada() {
    let Loja { mut a, queijo, calabresa, pizza_queijo, pizza_calabresa, refrigerante } = loja();
    let p = pedido(&[(&[pizza_queijo, pizza_calabresa], 1)]);
    assert_eq!(a.app.registrar_venda(&p).unwrap().total, reais(6000));
    assert_eq!((estoque(&a.app, queijo), estoque(&a.app, calabresa)), (9700, 9900));

    a.app.salvar_regra_meio_a_meio(RegraMeioAMeio::Media).unwrap();
    assert_eq!(a.app.registrar_venda(&p).unwrap().total, reais(5500));

    let hoje = a.app.hoje();
    let venda = a.app.vendas(hoje, hoje).unwrap().remove(0);
    assert_eq!(venda.itens[0].descricao, "Meio a meio (Grande): Muçarela / Calabresa");
    // (400 g × 0,04 + 200 g × 0,04 + 200 g × 0,03) / 2 = R$ 15,00.
    assert_eq!(venda.itens[0].custo_unitario.preco_por(1), Ok(reais(1500)));
    recusado(a.app.registrar_venda(&pedido(&[(&[pizza_queijo, refrigerante], 1)])), "mesmo tamanho");
    recusado(a.app.registrar_venda(&pedido(&[(&[pizza_queijo, pizza_queijo], 1)])), "diferentes");
}

#[test]
fn venda_confere_o_pedido() {
    let Loja { mut a, pizza_queijo, .. } = loja();
    let bom = pedido(&[(&[pizza_queijo], 1)]);
    recusado(a.app.registrar_venda(&pedido(&[])), "pelo menos um produto");
    recusado(a.app.registrar_venda(&pedido(&[(&[pizza_queijo], 0)])), "maior que zero");
    recusado(a.app.registrar_venda(&pedido(&[(&[999], 1)])), "não está mais disponível");
    recusado(a.app.registrar_venda(&Pedido { desconto: reais(5001), ..bom.clone() }), "desconto");
    recusado(
        a.app.registrar_venda(&Pedido { forma_pagamento: FormaPagamento::Fiado, ..bom.clone() }),
        "escolha o cliente",
    );
    let amanha = (a.app.hoje() + Days::new(1)).and_hms_opt(12, 0, 0);
    recusado(a.app.registrar_venda(&Pedido { data_hora: amanha, ..bom.clone() }), "futuro");
    // Taxa de entrega só vale no delivery.
    let balcao = Pedido { taxa_entrega: reais(800), ..bom };
    assert_eq!(a.app.registrar_venda(&balcao).unwrap().total, reais(5000));
    let hoje = a.app.hoje();
    assert_eq!(a.app.vendas(hoje, hoje).unwrap().len(), 1);
}

#[test]
fn estoque_pode_ficar_negativo_e_avisa_uma_vez() {
    let Loja { mut a, queijo, pizza_queijo, .. } = loja();
    let atual = a.app.insumos().unwrap().into_iter().find(|i| i.id == queijo).unwrap();
    a.app.salvar_insumo(&Insumo { estoque_minimo: kg(1), ..atual }).unwrap();
    let grande = a.app.registrar_venda(&pedido(&[(&[pizza_queijo], 23)])).unwrap();
    assert_eq!(grande.estoque_baixo, ["Muçarela"]);
    let seguinte = a.app.registrar_venda(&pedido(&[(&[pizza_queijo], 5)])).unwrap();
    assert!(seguinte.estoque_baixo.is_empty());
    assert_eq!(estoque(&a.app, queijo), 10_000 - 28 * 400);
}

#[test]
fn fiado_so_entra_no_caixa_quando_recebido() {
    let Loja { mut a, pizza_queijo, .. } = loja();
    let ana = a.app.salvar_cliente(&cliente("Ana", "")).unwrap();
    let fiado = Pedido {
        cliente_id: Some(ana),
        forma_pagamento: FormaPagamento::Fiado,
        ..pedido(&[(&[pizza_queijo], 1)])
    };
    let venda = a.app.registrar_venda(&fiado).unwrap();
    assert_eq!(saldo_do_caixa(&a), 0);
    let recebimento = |valor| RecebimentoFiado {
        id: NOVO,
        venda_id: venda.id,
        data: chrono::Local::now().date_naive(),
        valor: reais(valor),
        forma_pagamento: FormaPagamento::Dinheiro,
    };
    a.app.receber_fiado(&recebimento(2000)).unwrap();
    assert_eq!(a.app.fiados_em_aberto().unwrap()[0].saldo(), reais(3000));
    recusado(a.app.receber_fiado(&recebimento(3001)), "R$ 30,00");
    a.app.receber_fiado(&recebimento(3000)).unwrap();
    assert!(a.app.fiados_em_aberto().unwrap().is_empty());
    assert_eq!(saldo_do_caixa(&a), 5000);

    a.app.cancelar_venda(venda.id, "Engano").unwrap();
    assert_eq!(saldo_do_caixa(&a), 0);
    recusado(a.app.receber_fiado(&recebimento(1)), "não está mais em aberto");
}

#[test]
fn historico_do_cliente_e_resumo_do_dia() {
    let Loja { mut a, pizza_queijo, refrigerante, .. } = loja();
    let ana = a.app.salvar_cliente(&cliente("Ana", "")).unwrap();
    let da_ana = |itens: &[(&[Id], i64)]| Pedido { cliente_id: Some(ana), ..pedido(itens) };
    let ontem = (a.app.hoje() - Days::new(1)).and_hms_opt(23, 59, 59);
    a.app.registrar_venda(&Pedido { data_hora: ontem, ..da_ana(&[(&[pizza_queijo], 1)]) }).unwrap();
    a.app.registrar_venda(&da_ana(&[(&[refrigerante], 1)])).unwrap();
    let cancelada = a.app.registrar_venda(&da_ana(&[(&[pizza_queijo], 9)])).unwrap();
    a.app.cancelar_venda(cancelada.id, "Teste").unwrap();

    let historico = a.app.historico_dos_clientes().unwrap()[&ana];
    assert_eq!((historico.pedidos, historico.total), (2, reais(6200)));
    assert_eq!(historico.ticket_medio(), reais(3100));
    assert_eq!(a.app.vendas_do_cliente(ana).unwrap().len(), 3);

    let hoje = a.app.hoje();
    let resumo = ResumoVendas::de(&a.app.vendas(hoje, hoje).unwrap());
    assert_eq!((resumo.quantidade, resumo.total), (1, reais(1200)));
    // Quem comprou não é apagado, nem o que foi vendido.
    assert_eq!(a.app.excluir(Cadastro::Cliente, ana).unwrap(), Exclusao::Desativado);
    assert_eq!(a.app.excluir(Cadastro::Produto, pizza_queijo).unwrap(), Exclusao::Desativado);
    let guardado = a.app.produtos().unwrap().into_iter().find(|p| p.produto.id == pizza_queijo).unwrap();
    assert_eq!(guardado.produto.ficha.len(), 1);
}

#[test]
fn lancamentos_manuais_e_extrato_com_saldo() {
    let Loja { mut a, queijo, pizza_queijo, .. } = loja();
    let quilos = Quantidade::de_milesimos;
    a.app.registrar_venda(&pedido(&[(&[pizza_queijo], 5)])).unwrap(); // 8 kg
    a.app.lancar_no_estoque(queijo, LancamentoManual::Perda(kg(1)), "Estragou").unwrap(); // 7 kg
    a.app.lancar_no_estoque(queijo, LancamentoManual::Contagem(quilos(7_500_000)), "").unwrap();
    recusado(a.app.lancar_no_estoque(queijo, LancamentoManual::Contagem(quilos(7_500_000)), ""), "já está");
    recusado(a.app.lancar_no_estoque(queijo, LancamentoManual::Saida(quilos(0)), ""), "maior que zero");

    let hoje = a.app.hoje();
    let extrato = a.app.extrato_do_estoque(Some(queijo), hoje, hoje).unwrap();
    let resumo: Vec<_> = extrato.iter().map(|l| (l.movimento.tipo, l.saldo.milesimos() / 1000)).collect();
    use TipoMovimento::{Ajuste, Perda, Saida};
    assert_eq!(resumo, [(Ajuste, 7500), (Perda, 7000), (Saida, 8000), (Ajuste, 10_000)]);
    assert_eq!(extrato[1].movimento.motivo, "Estragou");
    let ontem = hoje - Days::new(1);
    assert!(a.app.extrato_do_estoque(None, ontem, ontem).unwrap().is_empty());
}

#[test]
fn comanda_traz_sabores_combos_e_endereco_so_na_entrega() {
    let Ambiente { mut app, _raiz, .. } = ambiente();
    let queijo = app.salvar_insumo(&insumo("Muçarela", 4000, kg(10))).unwrap();
    let ficha = || vec![(Componente::Insumo(queijo), 100)];
    let a = app.salvar_produto(&produto("Calabresa", ficha())).unwrap();
    let b = app.salvar_produto(&produto("Portuguesa", ficha())).unwrap();
    let mut combo = produto("Combo", vec![(Componente::Produto(a), 2)]);
    let categorias = app.categorias_produto().unwrap();
    combo.categoria_id = categorias.iter().find(|c| c.tipo == TipoProduto::Combo).unwrap().id;
    let combo = app.salvar_produto(&combo).unwrap();
    let mut ana = cliente("Ana", "11911111111");
    ana.endereco = "Rua A, 1".into();
    let ana = app.salvar_cliente(&ana).unwrap();
    let item = |sabores: Vec<i64>, unidades| ItemPedido { sabores, unidades, brinde: false };
    let mut pedido = Pedido {
        data_hora: None,
        canal: Canal::Delivery,
        cliente_id: Some(ana),
        forma_pagamento: FormaPagamento::Pix,
        desconto: Dinheiro::ZERO,
        taxa_entrega: Dinheiro::ZERO,
        itens: vec![item(vec![a], 1), item(vec![a, b], 2), item(vec![combo], 3)],
    };
    let id = app.registrar_venda(&pedido).unwrap().id;
    let c = app.comanda(id).unwrap();
    let itens: Vec<_> =
        c.itens.iter().map(|i| (i.quantidade.as_str(), i.nome.as_str(), i.detalhes.join(", "))).collect();
    assert_eq!(
        itens,
        [
            ("1", "Pizza inteira", "Calabresa".to_owned()),
            ("2", "Pizza meio a meio", "1/2 Calabresa, 1/2 Portuguesa".to_owned()),
            ("3", "Combo", "6x Calabresa".to_owned()),
        ]
    );
    assert_eq!((c.unidades.as_str(), c.cliente.as_str(), c.endereco.as_str()), ("6", "Ana", "Rua A, 1"));
    pedido.canal = Canal::Balcao;
    let id = app.registrar_venda(&pedido).unwrap().id;
    assert_eq!(app.comanda(id).unwrap().endereco, "");
    recusado(app.comanda(999), "não existe");
}
