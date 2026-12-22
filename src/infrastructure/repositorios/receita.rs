use chrono::NaiveDate;
use rusqlite::{Connection, params};

use super::listar as consultar;
use crate::domain::receita::ReceitaManual;
use crate::domain::{Id, NOVO};
use crate::erro::Resultado;

/// Receitas manuais do período, incluindo as duas datas.
pub fn listar(conexao: &Connection, inicio: NaiveDate, fim: NaiveDate) -> Resultado<Vec<ReceitaManual>> {
    consultar(
        conexao,
        "SELECT id, categoria_id, data, descricao, valor, observacoes
           FROM receita_manual WHERE data BETWEEN ?1 AND ?2 ORDER BY data, id",
        params![inicio, fim],
        |l| {
            Ok(ReceitaManual {
                id: l.get(0)?,
                categoria_id: l.get(1)?,
                data: l.get(2)?,
                descricao: l.get(3)?,
                valor: l.get(4)?,
                observacoes: l.get(5)?,
            })
        },
    )
}

pub fn salvar(conexao: &Connection, r: &ReceitaManual) -> Resultado<Id> {
    if r.id == NOVO {
        conexao.execute(
            "INSERT INTO receita_manual (categoria_id, data, descricao, valor, observacoes)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![r.categoria_id, r.data, r.descricao, r.valor, r.observacoes],
        )?;
        return Ok(conexao.last_insert_rowid());
    }
    conexao.execute(
        "UPDATE receita_manual SET categoria_id = ?2, data = ?3, descricao = ?4, valor = ?5, observacoes = ?6
          WHERE id = ?1",
        params![r.id, r.categoria_id, r.data, r.descricao, r.valor, r.observacoes],
    )?;
    Ok(r.id)
}

pub fn excluir(conexao: &Connection, id: Id) -> Resultado<()> {
    conexao.execute("DELETE FROM receita_manual WHERE id = ?1", params![id])?;
    Ok(())
}
