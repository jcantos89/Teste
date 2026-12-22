use chrono::NaiveDate;

use super::Id;
use super::dinheiro::Dinheiro;

enum_codigo! {
    Frequencia {
        Semanal => "semanal", "Semanal";
        Mensal => "mensal", "Mensal";
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Despesa {
    pub id: Id,
    pub categoria_id: Id,
    pub recorrente_id: Option<Id>,
    pub descricao: String,
    pub valor: Dinheiro,
    pub vencimento: NaiveDate,
    pub pago_em: Option<NaiveDate>,
    pub observacoes: String,
}

/// Modelo que gera uma [`Despesa`] a cada vencimento.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DespesaRecorrente {
    pub id: Id,
    pub categoria_id: Id,
    pub descricao: String,
    pub valor: Dinheiro,
    pub frequencia: Frequencia,
    pub proximo_vencimento: NaiveDate,
    /// Dia desejado do mês; em meses curtos, vale o último dia.
    pub dia_mes: u32,
    pub ativo: bool,
}
