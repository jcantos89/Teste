use chrono::NaiveDate;

use super::Id;
use super::dinheiro::Dinheiro;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceitaManual {
    pub id: Id,
    pub categoria_id: Id,
    pub data: NaiveDate,
    pub descricao: String,
    pub valor: Dinheiro,
    pub observacoes: String,
}
