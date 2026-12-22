use chrono::{NaiveDate, NaiveDateTime};

use super::Id;
use super::dinheiro::Dinheiro;
use super::quantidade::{CustoUnitario, Quantidade, UnidadeExibicao};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fornecedor {
    pub id: Id,
    pub nome: String,
    pub telefone: String,
    pub observacoes: String,
    pub ativo: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Insumo {
    pub id: Id,
    pub nome: String,
    pub categoria_id: Id,
    pub unidade: UnidadeExibicao,
    pub fator_conversao: i64,
    pub custo_medio: CustoUnitario,
    pub custo_ultima_compra: CustoUnitario,
    pub estoque_atual: Quantidade,
    pub estoque_minimo: Quantidade,
    pub fornecedor_id: Option<Id>,
    pub ativo: bool,
}

impl Insumo {
    /// Saldo negativo é falta de contagem, não dinheiro a menos na prateleira.
    pub fn valor_em_estoque(&self) -> Dinheiro {
        self.custo_medio.total(self.estoque_atual.max(Quantidade::ZERO)).unwrap_or_default()
    }

    /// Regra do alerta visual: estoque atual menor ou igual ao mínimo.
    /// Quem ainda não tem custo, estoque nem mínimo só foi cadastrado, não está em falta.
    pub fn estoque_baixo(&self) -> bool {
        let sem_dados = self.custo_medio == CustoUnitario::ZERO
            && self.estoque_atual == Quantidade::ZERO
            && self.estoque_minimo == Quantidade::ZERO;
        !sem_dados && self.estoque_atual <= self.estoque_minimo
    }
}

enum_codigo! {
    FormaPagamentoCompra {
        Dinheiro => "dinheiro", "Dinheiro";
        Pix => "pix", "Pix";
        Debito => "debito", "Débito";
        Credito => "credito", "Crédito";
        Boleto => "boleto", "Boleto";
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compra {
    pub id: Id,
    pub data: NaiveDate,
    pub fornecedor_id: Option<Id>,
    pub total: Dinheiro,
    pub forma_pagamento: FormaPagamentoCompra,
    pub vencimento: NaiveDate,
    pub pago_em: Option<NaiveDate>,
    pub cancelada_em: Option<NaiveDateTime>,
    pub observacoes: String,
    pub itens: Vec<CompraItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompraItem {
    pub insumo_id: Id,
    pub quantidade: Quantidade,
    pub valor_total: Dinheiro,
}
