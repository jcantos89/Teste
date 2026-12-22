use chrono::NaiveDateTime;
use rusqlite::{Connection, params};

use crate::domain::Id;
use crate::erro::Resultado;

pub fn registrar(
    conexao: &Connection,
    quando: NaiveDateTime,
    acao: &str,
    entidade: &str,
    id: Id,
    detalhe: &str,
) -> Resultado<()> {
    conexao.execute(
        "INSERT INTO log_evento (data_hora, acao, entidade, entidade_id, detalhe) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![quando, acao, entidade, id, detalhe],
    )?;
    Ok(())
}
