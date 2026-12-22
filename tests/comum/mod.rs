//! Construtores usados por mais de um arquivo de teste.
#![allow(dead_code)]

use pizzaria_gestor::application::Aplicacao;
use pizzaria_gestor::config::Pastas;
use pizzaria_gestor::domain::cliente::Cliente;
use pizzaria_gestor::domain::dinheiro::Dinheiro;
use pizzaria_gestor::domain::insumo::{Compra, CompraItem, FormaPagamentoCompra, Insumo};
use pizzaria_gestor::domain::percentual::Percentual;
use pizzaria_gestor::domain::produto::{Componente, FichaItem, Produto};
use pizzaria_gestor::domain::quantidade::{CustoUnitario, Quantidade, UnidadeExibicao};
use pizzaria_gestor::domain::{Id, NOVO};
use pizzaria_gestor::erro::{ErroApp, Resultado};
use tempfile::TempDir;

pub struct Ambiente {
    pub app: Aplicacao,
    pub pastas: Pastas,
    pub _raiz: TempDir,
}

pub fn ambiente() -> Ambiente {
    let raiz = tempfile::tempdir().unwrap();
    let pastas = Pastas::em(raiz.path());
    Ambiente { app: Aplicacao::iniciar(&pastas).unwrap(), pastas, _raiz: raiz }
}

pub fn reais(centavos: i64) -> Dinheiro {
    Dinheiro::de_centavos(centavos)
}
pub fn kg(quilos: i64) -> Quantidade {
    Quantidade::de_milesimos(quilos * 1_000_000)
}

pub fn insumo(nome: &str, preco_kg: i64, estoque: Quantidade) -> Insumo {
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

pub fn produto(nome: &str, ficha: Vec<(Componente, i64)>) -> Produto {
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

pub fn compra(app: &Aplicacao, itens: &[(Id, Quantidade, i64)]) -> Compra {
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

pub fn cliente(nome: &str, telefone: &str) -> Cliente {
    Cliente {
        id: NOVO,
        nome: nome.into(),
        telefone: telefone.into(),
        endereco: String::new(),
        bairro: String::new(),
        aniversario: None,
        observacoes: String::new(),
        ativo: true,
        fiel: false,
        tags: vec![],
    }
}

#[track_caller]
pub fn recusado<T: std::fmt::Debug>(resultado: Resultado<T>, trecho: &str) {
    match resultado {
        Err(ErroApp::Validacao(m)) if m.contains(trecho) => {}
        outro => panic!("esperava recusa com \"{trecho}\", veio {outro:?}"),
    }
}
