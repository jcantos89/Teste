//! Clientes fiéis, brindes, receitas a completar e o cardápio dos panfletos.

mod comum;

use chrono::Days;
use comum::*;
use pizzaria_gestor::application::Aplicacao;
use pizzaria_gestor::application::vendas::{ItemPedido, Pedido};
use pizzaria_gestor::domain::Id;
use pizzaria_gestor::domain::dinheiro::Dinheiro;
use pizzaria_gestor::domain::fidelidade::RegraFidelidade;
use pizzaria_gestor::domain::produto::{Componente, TipoProduto};
use pizzaria_gestor::domain::quantidade::Quantidade;
use pizzaria_gestor::domain::venda::{Canal, FormaPagamento};

fn item(produto: Id, brinde: bool) -> ItemPedido {
    ItemPedido { sabores: vec![produto], unidades: 1, brinde }
}

fn vender(app: &mut Aplicacao, cliente: Option<Id>, dias_atras: u64, itens: Vec<ItemPedido>) -> Pedido {
    Pedido {
        data_hora: (app.hoje() - Days::new(dias_atras)).and_hms_opt(0, 0, 0),
        canal: Canal::Balcao,
        cliente_id: cliente,
        forma_pagamento: FormaPagamento::Pix,
        desconto: Dinheiro::ZERO,
        taxa_entrega: Dinheiro::ZERO,
        itens,
    }
}

#[test]
fn pedidos_recentes_dao_o_selo_e_o_brinde_recomeca_a_conta() {
    let Ambiente { mut app, _raiz, .. } = ambiente();
    let queijo = app.salvar_insumo(&insumo("Muçarela", 4000, kg(10))).unwrap();
    let esfiha = app.salvar_produto(&produto("Esfiha", vec![(Componente::Insumo(queijo), 50)])).unwrap();
    let ana = app.salvar_cliente(&cliente("Ana", "")).unwrap();
    app.salvar_regra_de_fidelidade(&RegraFidelidade { pedidos: 2, dias: 30, brinde: String::new() }).unwrap();
    recusado(
        app.salvar_regra_de_fidelidade(&RegraFidelidade { pedidos: 0, ..RegraFidelidade::default() }),
        "1.000",
    );
    let situacao = |app: &Aplicacao| {
        let regra = app.regra_de_fidelidade().unwrap();
        let h = app.historico_dos_clientes().unwrap().get(&ana).copied().unwrap_or_default();
        (h.pedidos, h.recentes, regra.fiel(false, &h), regra.merece_brinde(false, &h))
    };
    // Um pedido velho demais não conta para o selo.
    for dias in [40, 20] {
        let p = vender(&mut app, Some(ana), dias, vec![item(esfiha, false)]);
        app.registrar_venda(&p).unwrap();
    }
    assert_eq!(situacao(&app), (2, 1, false, false));
    let p = vender(&mut app, Some(ana), 10, vec![item(esfiha, false)]);
    app.registrar_venda(&p).unwrap();
    assert_eq!(situacao(&app), (3, 2, true, true));

    let sem_cliente = vender(&mut app, None, 5, vec![item(esfiha, true)]);
    recusado(app.registrar_venda(&sem_cliente), "escolha o cliente");
    let estoque = |app: &Aplicacao| app.insumos().unwrap()[0].estoque_atual.milesimos();
    let antes = estoque(&app);
    let p = vender(&mut app, Some(ana), 5, vec![item(esfiha, false), item(esfiha, true)]);
    let com_brinde = app.registrar_venda(&p).unwrap();
    // Cobra uma, baixa duas.
    let preco = app.produtos().unwrap()[0].produto.preco_venda;
    assert_eq!((com_brinde.total, antes - estoque(&app)), (preco, 100_000));
    assert_eq!(situacao(&app), (4, 3, true, false));
    for dias in [4, 3] {
        let p = vender(&mut app, Some(ana), dias, vec![item(esfiha, false)]);
        app.registrar_venda(&p).unwrap();
    }
    assert!(situacao(&app).3);
    // Cancelar a venda do brinde é como se ele não tivesse sido dado.
    app.cancelar_venda(com_brinde.id, "Engano").unwrap();
    assert_eq!(app.historico_dos_clientes().unwrap()[&ana].ultimo_brinde, None);
}

#[test]
fn receita_sem_quantidade_nao_sugere_preco_nem_baixa_estoque() {
    let Ambiente { mut app, _raiz, .. } = ambiente();
    let queijo = app.salvar_insumo(&insumo("Muçarela", 4000, kg(10))).unwrap();
    let bacon = app.salvar_insumo(&insumo("Bacon", 3000, kg(1))).unwrap();
    let ficha = vec![(Componente::Insumo(queijo), 100), (Componente::Insumo(bacon), 0)];
    let id = app.salvar_produto(&produto("Pizza", ficha)).unwrap();
    app.salvar_produto(&produto("Combo", vec![(Componente::Produto(id), 1)])).unwrap();
    let lista = app.produtos().unwrap();
    assert!(lista.iter().all(|p| p.receita_incompleta
        && p.preco_sugerido == Dinheiro::ZERO
        && p.produto.preco_venda == Dinheiro::ZERO
        && !p.revisar_preco));

    let mut pizza = lista[1].produto.clone();
    (pizza.preco_manual, pizza.preco_venda) = (true, reais(5000));
    app.salvar_produto(&pizza).unwrap();
    let p = vender(&mut app, None, 0, vec![item(id, false)]);
    app.registrar_venda(&p).unwrap();
    let estoque: Vec<_> = app.insumos().unwrap().iter().map(|i| i.estoque_atual.milesimos()).collect();
    assert_eq!(estoque, [1_000_000, 9_900_000]);

    pizza.ficha[1].quantidade = Quantidade::de_milesimos(20_000);
    pizza.preco_manual = false;
    app.salvar_produto(&pizza).unwrap();
    let lista = app.produtos().unwrap();
    assert!(lista.iter().all(|p| !p.receita_incompleta));
    assert_eq!(lista[1].produto.preco_venda, reais(1150)); // (R$ 4,00 + R$ 0,60) / 40%
    pizza.ficha[1].quantidade = Quantidade::de_milesimos(-1);
    recusado(app.salvar_produto(&pizza), "não podem ser negativas");
}

#[test]
fn cardapio_dos_panfletos_completa_sem_repetir_nem_mudar_o_que_existe() {
    let Ambiente { mut app, _raiz, .. } = ambiente();
    let meu = app.salvar_insumo(&insumo("mucarela", 4000, kg(3))).unwrap();
    app.salvar_produto(&produto("Calabresa", vec![(Componente::Insumo(meu), 300)])).unwrap();

    let novos = app.carregar_cardapio_do_panfleto().unwrap();
    // 48 pizzas menos a Calabresa que já existia, 80 esfihas com os dois chocolates separados e 12 bebidas.
    assert_eq!((novos.produtos, novos.insumos), (47 + 82 + 12, 41 + 12));
    let produtos = app.produtos().unwrap();
    let insumos = app.insumos().unwrap();
    let categorias = app.categorias_produto().unwrap();
    let calabresa: Vec<_> = produtos.iter().filter(|p| p.produto.nome == "Calabresa").collect();
    assert_eq!((calabresa.len(), calabresa[0].produto.preco_venda), (1, reais(3000)));

    for p in produtos.iter().filter(|p| p.produto.nome != "Calabresa") {
        let bebida =
            categorias.iter().any(|c| c.id == p.produto.categoria_id && c.tipo == TipoProduto::Bebida);
        assert_eq!(p.produto.preco_venda, Dinheiro::ZERO, "{}", p.produto.nome);
        assert!(!p.produto.ficha.is_empty() && p.receita_incompleta != bebida, "{}", p.produto.nome);
    }
    let novos_insumos: Vec<_> = insumos.iter().filter(|i| i.id != meu).collect();
    assert!(novos_insumos.iter().all(|i| i.estoque_atual == Quantidade::ZERO && !i.estoque_baixo()));
    // Nenhum ingrediente sobra sem produto.
    for i in &insumos {
        let usado =
            produtos.iter().any(|p| p.produto.ficha.iter().any(|f| f.componente == Componente::Insumo(i.id)));
        assert!(usado, "{}", i.nome);
    }
    assert!(categorias.iter().any(|c| c.nome == "Bebidas alcoólicas" && c.bebida_alcoolica));

    let de_novo = app.carregar_cardapio_do_panfleto().unwrap();
    assert_eq!((de_novo.produtos, de_novo.insumos), (0, 0));
}
