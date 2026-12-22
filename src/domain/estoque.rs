use chrono::NaiveDateTime;

use super::Id;
use super::quantidade::{CustoUnitario, Quantidade};

enum_codigo! {
    TipoMovimento {
        Entrada => "entrada", "Entrada";
        Saida => "saida", "Saída";
        Ajuste => "ajuste", "Ajuste";
        Perda => "perda", "Perda";
        Estorno => "estorno", "Estorno";
    }
}

/// O que originou o movimento, quando não foi lançado à mão.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrigemMovimento {
    Manual,
    Venda(Id),
    Compra(Id),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovimentoEstoque {
    pub id: Id,
    pub insumo_id: Id,
    pub data_hora: NaiveDateTime,
    pub tipo: TipoMovimento,
    /// Positiva entra no estoque; negativa sai.
    pub quantidade: Quantidade,
    pub custo_unitario: CustoUnitario,
    pub origem: OrigemMovimento,
    pub motivo: String,
}

/// Movimento com o saldo do insumo logo depois dele.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinhaExtrato {
    pub movimento: MovimentoEstoque,
    pub saldo: Quantidade,
}

/// O que o usuário pode lançar à mão, sempre com quantidade positiva.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LancamentoManual {
    Perda(Quantidade),
    Saida(Quantidade),
    /// Quanto há de fato na prateleira; o sistema lança a diferença.
    Contagem(Quantidade),
}
