use chrono::NaiveDate;
use rusqlite::{Connection, params};

use super::listar as consultar;
use crate::domain::despesa::{Despesa, DespesaRecorrente};
use crate::domain::{Id, NOVO};
use crate::erro::Resultado;

/// Despesas com vencimento no período, incluindo as duas datas.
pub fn listar(conexao: &Connection, inicio: NaiveDate, fim: NaiveDate) -> Resultado<Vec<Despesa>> {
    consultar(
        conexao,
        "SELECT id, categoria_id, recorrente_id, descricao, valor, vencimento, pago_em, observacoes
           FROM despesa WHERE vencimento BETWEEN ?1 AND ?2 ORDER BY vencimento, id",
        params![inicio, fim],
        |l| {
            Ok(Despesa {
                id: l.get(0)?,
                categoria_id: l.get(1)?,
                recorrente_id: l.get(2)?,
                descricao: l.get(3)?,
                valor: l.get(4)?,
                vencimento: l.get(5)?,
                pago_em: l.get(6)?,
                observacoes: l.get(7)?,
            })
        },
    )
}

/// Um vencimento já lançado pela mesma recorrência não é criado de novo.
pub fn salvar(conexao: &Connection, d: &Despesa) -> Resultado<Id> {
    if d.id == NOVO {
        conexao.execute(
            "INSERT INTO despesa (categoria_id, recorrente_id, descricao, valor, vencimento, pago_em, observacoes)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT (recorrente_id, vencimento) DO NOTHING",
            params![
                d.categoria_id,
                d.recorrente_id,
                d.descricao,
                d.valor,
                d.vencimento,
                d.pago_em,
                d.observacoes
            ],
        )?;
        return Ok(conexao.last_insert_rowid());
    }
    conexao.execute(
        "UPDATE despesa SET categoria_id = ?2, descricao = ?3, valor = ?4, vencimento = ?5, pago_em = ?6,
             observacoes = ?7
         WHERE id = ?1",
        params![d.id, d.categoria_id, d.descricao, d.valor, d.vencimento, d.pago_em, d.observacoes],
    )?;
    Ok(d.id)
}

pub fn definir_pagamento(conexao: &Connection, id: Id, pago_em: Option<NaiveDate>) -> Resultado<()> {
    conexao.execute("UPDATE despesa SET pago_em = ?2 WHERE id = ?1", params![id, pago_em])?;
    Ok(())
}

pub fn excluir(conexao: &Connection, id: Id) -> Resultado<()> {
    conexao.execute("DELETE FROM despesa WHERE id = ?1", params![id])?;
    Ok(())
}

pub fn listar_recorrentes(conexao: &Connection) -> Resultado<Vec<DespesaRecorrente>> {
    consultar(
        conexao,
        "SELECT id, categoria_id, descricao, valor, frequencia, proximo_vencimento, dia_mes, ativo
           FROM despesa_recorrente ORDER BY ativo DESC, proximo_vencimento, id",
        [],
        |l| {
            Ok(DespesaRecorrente {
                id: l.get(0)?,
                categoria_id: l.get(1)?,
                descricao: l.get(2)?,
                valor: l.get(3)?,
                frequencia: l.get(4)?,
                proximo_vencimento: l.get(5)?,
                dia_mes: l.get(6)?,
                ativo: l.get(7)?,
            })
        },
    )
}

pub fn salvar_recorrente(conexao: &Connection, r: &DespesaRecorrente) -> Resultado<Id> {
    if r.id == NOVO {
        conexao.execute(
            "INSERT INTO despesa_recorrente
                 (categoria_id, descricao, valor, frequencia, proximo_vencimento, dia_mes, ativo)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                r.categoria_id,
                r.descricao,
                r.valor,
                r.frequencia,
                r.proximo_vencimento,
                r.dia_mes,
                r.ativo
            ],
        )?;
        return Ok(conexao.last_insert_rowid());
    }
    conexao.execute(
        "UPDATE despesa_recorrente SET categoria_id = ?2, descricao = ?3, valor = ?4, proximo_vencimento = ?5,
             ativo = ?6
         WHERE id = ?1",
        params![r.id, r.categoria_id, r.descricao, r.valor, r.proximo_vencimento, r.ativo],
    )?;
    Ok(r.id)
}

/// As despesas já lançadas continuam; apenas deixam de apontar para o modelo.
pub fn excluir_recorrente(conexao: &Connection, id: Id) -> Resultado<()> {
    conexao.execute("DELETE FROM despesa_recorrente WHERE id = ?1", params![id])?;
    Ok(())
}
