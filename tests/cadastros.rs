//! Casos de uso dos cadastros, do serviço até o arquivo do banco.

use chrono::{Days, NaiveDate};
use pizzaria_gestor::application::Aplicacao;
use pizzaria_gestor::application::cadastros::{Cadastro, Exclusao, Lista};
use pizzaria_gestor::config::Pastas;
use pizzaria_gestor::domain::cliente::{Cliente, Tag};
use pizzaria_gestor::domain::data::{primeiro_dia_do_mes, ultimo_dia_do_mes};
use pizzaria_gestor::domain::despesa::{Despesa, Frequencia};
use pizzaria_gestor::domain::dinheiro::Dinheiro;
use pizzaria_gestor::domain::funcionario::{Funcionario, PagamentoFuncionario, Vinculo};
use pizzaria_gestor::domain::insumo::{Compra, CompraItem, FormaPagamentoCompra, Fornecedor, Insumo};
use pizzaria_gestor::domain::percentual::Percentual;
use pizzaria_gestor::domain::produto::{Componente, FichaItem, Produto};
use pizzaria_gestor::domain::quantidade::{CustoUnitario, Quantidade, UnidadeExibicao};
use pizzaria_gestor::domain::{Id, NOVO};
use pizzaria_gestor::erro::{ErroApp, ErroPreco, Resultado};
use tempfile::TempDir;

struct Ambiente {
    app: Aplicacao,
    pastas: Pastas,
    _raiz: TempDir,
}

fn ambiente() -> Ambiente {
    let raiz = tempfile::tempdir().unwrap();
    let pastas = Pastas::em(raiz.path());
    Ambiente { app: Aplicacao::iniciar(&pastas).unwrap(), pastas, _raiz: raiz }
}

fn reais(centavos: i64) -> Dinheiro {
    Dinheiro::de_centavos(centavos)
}
fn kg(quilos: i64) -> Quantidade {
    Quantidade::de_milesimos(quilos * 1_000_000)
}

fn insumo(nome: &str, preco_kg: i64, estoque: Quantidade) -> Insumo {
    Insumo {
        id: NOVO,
        nome: nome.into(),
        categoria_id: 1,
        unidade: UnidadeExibicao::Quilo,
        fator_conversao: 1000,
        custo_medio: CustoUnitario::de_preco(reais(preco_kg), 1000).unwrap(),
        custo_ultima_compra: CustoUnitario::ZERO,
        estoque_atual: estoque,
        estoque_minimo: Quantidade::ZERO,
        fornecedor_id: None,
        ativo: true,
    }
}

fn produto(nome: &str, ficha: Vec<(Componente, i64)>) -> Produto {
    Produto {
        id: NOVO,
        nome: nome.into(),
        categoria_id: 1,
        tamanho: String::new(),
        margem_desejada: Percentual::de_centesimos(6000),
        preco_venda: Dinheiro::ZERO,
        preco_manual: false,
        custo_revisado: CustoUnitario::ZERO,
        ativo: true,
        ficha: ficha
            .into_iter()
            .map(|(componente, un)| FichaItem { componente, quantidade: Quantidade::de_milesimos(un * 1000) })
            .collect(),
    }
}

fn compra(app: &Aplicacao, itens: &[(Id, Quantidade, i64)]) -> Compra {
    Compra {
        id: NOVO,
        data: app.hoje(),
        fornecedor_id: None,
        total: Dinheiro::ZERO,
        forma_pagamento: FormaPagamentoCompra::Pix,
        vencimento: app.hoje(),
        pago_em: Some(app.hoje()),
        cancelada_em: None,
        observacoes: String::new(),
        itens: itens
            .iter()
            .map(|&(insumo_id, quantidade, valor)| CompraItem {
                insumo_id,
                quantidade,
                valor_total: reais(valor),
            })
            .collect(),
    }
}

fn cliente(nome: &str, telefone: &str) -> Cliente {
    Cliente {
        id: NOVO,
        nome: nome.into(),
        telefone: telefone.into(),
        endereco: String::new(),
        bairro: String::new(),
        aniversario: None,
        observacoes: String::new(),
        ativo: true,
        tags: vec![],
    }
}

fn despesa(vencimento: NaiveDate) -> Despesa {
    Despesa {
        id: NOVO,
        categoria_id: 1,
        recorrente_id: None,
        descricao: "Aluguel".into(),
        valor: reais(250_000),
        vencimento,
        pago_em: None,
        observacoes: String::new(),
    }
}

#[track_caller]
fn recusado<T: std::fmt::Debug>(resultado: Resultado<T>, trecho: &str) {
    match resultado {
        Err(ErroApp::Validacao(m)) if m.contains(trecho) => {}
        outro => panic!("esperava recusa com \"{trecho}\", veio {outro:?}"),
    }
}

#[test]
fn compra_atualiza_estoque_e_custo_e_cancelar_desfaz() {
    let Ambiente { mut app, _raiz, .. } = ambiente();
    let id = app.salvar_insumo(&insumo("Muçarela", 3000, kg(10))).unwrap();
    app.registrar_compra(&compra(&app, &[(id, kg(10), 40_000)])).unwrap();

    let atual = &app.insumos().unwrap()[0];
    assert_eq!(atual.estoque_atual, kg(20));
    assert_eq!(atual.custo_medio.preco_por(1000), Ok(reais(3500)));
    assert_eq!(atual.custo_ultima_compra.preco_por(1000), Ok(reais(4000)));

    let registrada = app.compras().unwrap().remove(0);
    assert_eq!(registrada.total, reais(40_000));
    app.cancelar_compra(&registrada).unwrap();
    let atual = &app.insumos().unwrap()[0];
    assert_eq!(atual.estoque_atual, kg(10));
    assert_eq!(atual.custo_medio.preco_por(1000), Ok(reais(3000)));
    recusado(app.cancelar_compra(&registrada), "já estava cancelada");
    assert_eq!(app.insumos().unwrap()[0].estoque_atual, kg(10));
}

#[test]
fn mesmo_insumo_em_duas_linhas_da_compra_soma_certo() {
    let Ambiente { mut app, _raiz, .. } = ambiente();
    let id = app.salvar_insumo(&insumo("Farinha", 0, kg(0))).unwrap();
    app.registrar_compra(&compra(&app, &[(id, kg(1), 1000), (id, kg(3), 1000)])).unwrap();
    let atual = &app.insumos().unwrap()[0];
    assert_eq!((atual.estoque_atual, atual.custo_medio.preco_por(1000)), (kg(4), Ok(reais(500))));
    let registrada = app.compras().unwrap().remove(0);
    app.cancelar_compra(&registrada).unwrap();
    assert_eq!(app.insumos().unwrap()[0].estoque_atual, kg(0));
}

#[test]
fn compra_invalida_nao_deixa_rastro() {
    let Ambiente { mut app, _raiz, .. } = ambiente();
    let id = app.salvar_insumo(&insumo("Farinha", 500, kg(1))).unwrap();
    recusado(app.registrar_compra(&compra(&app, &[])), "pelo menos um insumo");
    // O segundo item falha depois de o primeiro já ter sido lançado.
    assert!(app.registrar_compra(&compra(&app, &[(id, kg(5), 100), (999, kg(1), 100)])).is_err());
    assert_eq!(app.insumos().unwrap()[0].estoque_atual, kg(1));
    assert!(app.compras().unwrap().is_empty());
}

#[test]
fn custo_do_insumo_chega_ao_produto_e_ao_combo() {
    let Ambiente { mut app, _raiz, .. } = ambiente();
    let queijo = app.salvar_insumo(&insumo("Muçarela", 4000, kg(10))).unwrap();
    let pizza = app.salvar_produto(&produto("Pizza", vec![(Componente::Insumo(queijo), 500)])).unwrap();
    app.salvar_produto(&produto("Combo", vec![(Componente::Produto(pizza), 2)])).unwrap();

    let lista = app.produtos().unwrap();
    let (combo, pizza_calculada) = (&lista[0], &lista[1]);
    // 500 g × R$ 40/kg = R$ 20; margem de 60% → R$ 50.
    assert_eq!(pizza_calculada.produto.preco_venda, reais(5000));
    assert_eq!(combo.produto.preco_venda, reais(10_000));
    assert!(!pizza_calculada.revisar_preco && !combo.revisar_preco);

    // Queijo passa para R$ 50/kg de média.
    app.registrar_compra(&compra(&app, &[(queijo, kg(10), 60_000)])).unwrap();
    let lista = app.produtos().unwrap();
    assert!(lista.iter().all(|p| p.revisar_preco));
    let pizza_calculada = lista[1].clone();
    assert_eq!(pizza_calculada.preco_sugerido, reais(6250));
    // O preço de venda não muda sozinho; a margem real mostra o efeito.
    assert_eq!(pizza_calculada.produto.preco_venda, reais(5000));
    assert_eq!(pizza_calculada.margem_real, Some(Percentual::de_centesimos(5000)));

    app.aplicar_preco_sugerido(&pizza_calculada).unwrap();
    app.manter_preco(&lista[0]).unwrap();
    let lista = app.produtos().unwrap();
    assert!(lista.iter().all(|p| !p.revisar_preco));
    assert_eq!(lista[1].produto.preco_venda, reais(6250));
    assert_eq!((lista[0].produto.preco_venda, lista[0].produto.preco_manual), (reais(10_000), true));
}

#[test]
fn ficha_recusa_ciclo_e_item_repetido() {
    let Ambiente { mut app, _raiz, .. } = ambiente();
    let a = app.salvar_produto(&produto("A", vec![])).unwrap();
    let b = app.salvar_produto(&produto("B", vec![(Componente::Produto(a), 1)])).unwrap();
    let ciclo = Produto { id: a, ..produto("A", vec![(Componente::Produto(b), 1)]) };
    assert!(matches!(app.salvar_produto(&ciclo), Err(ErroApp::Preco(ErroPreco::Ciclo))));
    let repetido = produto("C", vec![(Componente::Produto(a), 1), (Componente::Produto(a), 2)]);
    recusado(app.salvar_produto(&repetido), "repetido");
}

#[test]
fn excluir_preserva_historico_e_fichas() {
    let Ambiente { mut app, _raiz, .. } = ambiente();
    let usado = app.salvar_insumo(&insumo("Muçarela", 4000, kg(1))).unwrap();
    let com_estoque = app.salvar_insumo(&insumo("Farinha", 500, kg(1))).unwrap();
    let sem_uso = app.salvar_insumo(&insumo("Erro de digitação", 0, kg(0))).unwrap();
    app.salvar_produto(&produto("Pizza", vec![(Componente::Insumo(usado), 1)])).unwrap();

    recusado(app.excluir(Cadastro::Insumo, usado), "Pizza");
    assert_eq!(app.excluir(Cadastro::Insumo, com_estoque).unwrap(), Exclusao::Desativado);
    assert_eq!(app.excluir(Cadastro::Insumo, sem_uso).unwrap(), Exclusao::Excluido);
    assert_eq!(app.insumos().unwrap().len(), 2);
    app.reativar(Cadastro::Insumo, com_estoque).unwrap();
    assert!(app.insumos().unwrap().iter().all(|i| i.ativo));
}

#[test]
fn unidade_so_troca_dentro_da_mesma_grandeza_quando_ha_historico() {
    let Ambiente { mut app, _raiz, .. } = ambiente();
    let id = app.salvar_insumo(&insumo("Farinha", 500, kg(2))).unwrap();
    let atual = app.insumos().unwrap().remove(0);
    let em_gramas = Insumo { unidade: UnidadeExibicao::Grama, fator_conversao: 1, ..atual.clone() };
    app.salvar_insumo(&em_gramas).unwrap();
    let em_litros = Insumo { unidade: UnidadeExibicao::Litro, fator_conversao: 1000, ..atual };
    recusado(app.salvar_insumo(&em_litros), "já tem histórico");
    let salvo = app.insumos().unwrap().remove(0);
    assert_eq!((salvo.id, salvo.unidade, salvo.estoque_atual), (id, UnidadeExibicao::Grama, kg(2)));
}

#[test]
fn cliente_guarda_tags_e_recusa_telefone_repetido() {
    let Ambiente { mut app, _raiz, .. } = ambiente();
    recusado(app.salvar_cliente(&cliente("  ", "")), "nome");
    let vip = app.itens_da_lista(Lista::Tag).unwrap().remove(0);
    let ana = Cliente { tags: vec![Tag { id: vip.0, nome: vip.1 }], ..cliente(" Ana ", "11987654321") };
    let id = app.salvar_cliente(&ana).unwrap();
    let salva = app.clientes().unwrap().remove(0);
    assert_eq!((salva.nome.as_str(), salva.telefone.as_str()), ("Ana", "(11) 98765-4321"));
    assert_eq!(salva.tags[0].nome, "VIP");

    recusado(app.salvar_cliente(&cliente("Bia", "(11) 98765-4321")), "já é de Ana");
    app.salvar_cliente(&salva).unwrap(); // salvar a própria Ana de novo não conflita
    app.salvar_cliente(&cliente("Caio", "")).unwrap();
    app.salvar_cliente(&cliente("Duda", "")).unwrap();
    assert_eq!(app.excluir(Cadastro::Cliente, id).unwrap(), Exclusao::Excluido);
}

#[test]
fn listas_nao_duplicam_por_maiuscula_ou_acento() {
    let Ambiente { mut app, _raiz, .. } = ambiente();
    let antes = app.itens_da_lista(Lista::CategoriaDespesa).unwrap();
    let agua = antes.iter().find(|(_, nome)| nome == "Água").unwrap().0;
    assert_eq!(app.criar_item_da_lista(Lista::CategoriaDespesa, "AGUA ").unwrap(), agua);
    app.criar_item_da_lista(Lista::CategoriaDespesa, "Contador").unwrap();
    assert_eq!(app.itens_da_lista(Lista::CategoriaDespesa).unwrap().len(), antes.len() + 1);
}

#[test]
fn fornecedor_usado_em_compra_e_desativado() {
    let Ambiente { mut app, _raiz, .. } = ambiente();
    let f = Fornecedor {
        id: NOVO,
        nome: "Atacado".into(),
        telefone: "1133334444".into(),
        observacoes: String::new(),
        ativo: true,
    };
    let fornecedor = app.salvar_fornecedor(&f).unwrap();
    let farinha = app.salvar_insumo(&insumo("Farinha", 500, kg(0))).unwrap();
    let c = Compra { fornecedor_id: Some(fornecedor), ..compra(&app, &[(farinha, kg(1), 500)]) };
    app.registrar_compra(&c).unwrap();
    assert_eq!(app.excluir(Cadastro::Fornecedor, fornecedor).unwrap(), Exclusao::Desativado);
    assert_eq!(app.fornecedores().unwrap()[0].telefone, "(11) 3333-4444");
}

#[test]
fn pagamento_de_funcionario() {
    let Ambiente { mut app, _raiz, .. } = ambiente();
    let f = Funcionario {
        id: NOVO,
        nome: "Beto".into(),
        funcao: "Pizzaiolo".into(),
        salario_base: reais(200_000),
        data_admissao: None,
        vinculo: Vinculo::Clt,
        ativo: true,
    };
    let id = app.salvar_funcionario(&f).unwrap();
    let encargos = app.encargos().unwrap().calcular(f.vinculo, f.salario_base).unwrap();
    let pagamento = PagamentoFuncionario {
        id: NOVO,
        funcionario_id: id,
        competencia: NaiveDate::from_ymd_opt(2026, 11, 20).unwrap(),
        data: NaiveDate::from_ymd_opt(2026, 12, 5).unwrap(),
        valor: f.salario_base,
        fgts: encargos.fgts,
        inss_patronal: encargos.inss_patronal,
        provisao_13: encargos.provisao_13,
    };
    app.registrar_pagamento(&pagamento).unwrap();
    let lidos = app.pagamentos(id).unwrap();
    assert_eq!(lidos[0].competencia, NaiveDate::from_ymd_opt(2026, 11, 1).unwrap());
    assert_eq!(lidos[0].saida_de_caixa(), reais(216_000));
    assert_eq!(app.excluir(Cadastro::Funcionario, id).unwrap(), Exclusao::Desativado);
    app.excluir_pagamento(&lidos[0]).unwrap();
    assert!(app.pagamentos(id).unwrap().is_empty());
}

#[test]
fn recorrencia_lanca_uma_vez_por_vencimento_mesmo_reabrindo() {
    let Ambiente { mut app, pastas, _raiz } = ambiente();
    let mes = primeiro_dia_do_mes(app.hoje());
    app.salvar_despesa(&Despesa { pago_em: Some(mes), ..despesa(mes) }, Some(Frequencia::Mensal)).unwrap();
    assert_eq!(app.despesas_do_mes(mes).unwrap().len(), 1);

    let proximo_mes = ultimo_dia_do_mes(mes) + Days::new(1);
    app.lancar_recorrentes(proximo_mes).unwrap();
    app.lancar_recorrentes(proximo_mes).unwrap();
    drop(app);
    let app = Aplicacao::iniciar(&pastas).unwrap();
    assert_eq!(app.despesas_do_mes(mes).unwrap().len(), 1);
    let lancadas = app.despesas_do_mes(proximo_mes).unwrap();
    assert_eq!(lancadas.len(), 1);
    assert_eq!((lancadas[0].vencimento, lancadas[0].pago_em), (proximo_mes, None));
}

#[test]
fn recorrencia_pausada_nao_cobra_o_periodo_parado() {
    let Ambiente { mut app, _raiz, .. } = ambiente();
    let hoje = app.hoje();
    app.salvar_despesa(&despesa(hoje), Some(Frequencia::Semanal)).unwrap();
    let mut modelo = app.despesas_recorrentes().unwrap().remove(0);
    modelo.ativo = false;
    modelo.proximo_vencimento = hoje - Days::new(70);
    app.salvar_recorrente(&modelo).unwrap();
    app.lancar_recorrentes(hoje).unwrap();
    assert!(app.despesas_do_mes(hoje - Days::new(70)).unwrap().is_empty());

    // Retomar não lança nada do período parado nem repete o que já existe.
    let total = app.despesas_do_mes(hoje).unwrap().len();
    modelo.ativo = true;
    app.salvar_recorrente(&modelo).unwrap();
    assert!(app.despesas_do_mes(hoje - Days::new(70)).unwrap().is_empty());
    assert_eq!(app.despesas_do_mes(hoje).unwrap().len(), total);
}

#[test]
fn despesa_valida_campos_e_data_absurda() {
    let Ambiente { mut app, _raiz, .. } = ambiente();
    let hoje = app.hoje();
    recusado(app.salvar_despesa(&Despesa { valor: reais(0), ..despesa(hoje) }, None), "maior que zero");
    recusado(app.salvar_despesa(&Despesa { descricao: " ".into(), ..despesa(hoje) }, None), "descrição");
    let antiga = despesa(NaiveDate::from_ymd_opt(2002, 1, 1).unwrap());
    recusado(app.salvar_despesa(&antiga, Some(Frequencia::Mensal)), "um ano atrás");
    app.salvar_despesa(&antiga, None).unwrap();
}
