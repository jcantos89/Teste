use chrono::NaiveDate;

use super::Id;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    pub id: Id,
    pub nome: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cliente {
    pub id: Id,
    pub nome: String,
    pub telefone: String,
    pub endereco: String,
    pub bairro: String,
    pub aniversario: Option<NaiveDate>,
    pub observacoes: String,
    pub ativo: bool,
    /// Marcado como fiel pelo dono, mesmo sem atingir a regra.
    pub fiel: bool,
    pub tags: Vec<Tag>,
}
