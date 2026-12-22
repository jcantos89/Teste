use chrono::{NaiveDate, NaiveDateTime};

use super::Id;
use super::dinheiro::Dinheiro;
use super::percentual::Percentual;
use super::quantidade::{CustoUnitario, Quantidade};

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
