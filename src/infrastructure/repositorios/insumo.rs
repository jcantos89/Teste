use rusqlite::{Connection, OptionalExtension, Row, params};

use super::listar as consultar;
use crate::domain::insumo::{Fornecedor, Insumo};
use crate::domain::quantidade::CustoUnitario;
use crate::domain::{Id, NOVO};
use crate::erro::Resultado;

const COLUNAS: &str = "id, nome, categoria_id, unidade_exibicao, fator_conversao, custo_medio,
    custo_ultima_compra, estoque_atual, estoque_minimo, fornecedor_id, ativo";

fn ler(l: &Row<'_>) -> rusqlite::Result<Insumo> {
    Ok(Insumo {
        id: l.get(0)?,
        nome: l.get(1)?,
        categoria_id: l.get(2)?,
        unidade: l.get(3)?,
        fator_conversao: l.get(4)?,
        custo_medio: l.get(5)?,
        custo_ultima_compra: l.get(6)?,
        estoque_atual: l.get(7)?,
        estoque_minimo: l.get(8)?,
        fornecedor_id: l.get(9)?,
        ativo: l.get(10)?,
    })
}

pub fn listar(conexao: &Connection) -> Resultado<Vec<Insumo>> {
    consultar(conexao, &format!("SELECT {COLUNAS} FROM insumo"), [], ler)
}

pub fn buscar(conexao: &Connection, id: Id) -> Resultado<Option<Insumo>> {
    let sql = format!("SELECT {COLUNAS} FROM insumo WHERE id = ?1");
    Ok(conexao.query_row(&sql, params![id], ler).optional()?)
}

/// Não grava o estoque: ele só muda por movimentos.
pub fn salvar(conexao: &Connection, i: &Insumo) -> Resultado<Id> {
    if i.id == NOVO {
        conexao.execute(
            "INSERT INTO insumo (nome, categoria_id, unidade_exibicao, unidade_base, fator_conversao,
                 custo_medio, custo_ultima_compra, estoque_minimo, fornecedor_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6, ?7, ?8)",
            params![
                i.nome,
                i.categoria_id,
                i.unidade,
                i.unidade.base().codigo(),
                i.fator_conversao,
                i.custo_medio,
                i.estoque_minimo,
                i.fornecedor_id
            ],
        )?;
        return Ok(conexao.last_insert_rowid());
    }
    conexao.execute(
        "UPDATE insumo SET nome = ?2, categoria_id = ?3, unidade_exibicao = ?4, unidade_base = ?5,
             fator_conversao = ?6, custo_medio = ?7, estoque_minimo = ?8, fornecedor_id = ?9
         WHERE id = ?1",
        params![
            i.id,
            i.nome,
            i.categoria_id,
            i.unidade,
            i.unidade.base().codigo(),
            i.fator_conversao,
            i.custo_medio,
            i.estoque_minimo,
            i.fornecedor_id
        ],
    )?;
    Ok(i.id)
}

pub fn atualizar_custos(
    conexao: &Connection,
    id: Id,
    medio: CustoUnitario,
    ultima_compra: CustoUnitario,
) -> Resultado<()> {
    conexao.execute(
        "UPDATE insumo SET custo_medio = ?2, custo_ultima_compra = ?3 WHERE id = ?1",
        params![id, medio, ultima_compra],
    )?;
    Ok(())
}

pub fn tem_historico(conexao: &Connection, id: Id) -> Resultado<bool> {
    Ok(conexao.query_row(
        "SELECT EXISTS (SELECT 1 FROM movimento_estoque WHERE insumo_id = ?1)
             OR EXISTS (SELECT 1 FROM ficha_item WHERE insumo_id = ?1)
             OR EXISTS (SELECT 1 FROM compra_item WHERE insumo_id = ?1)",
        params![id],
        |l| l.get(0),
    )?)
}

pub fn listar_fornecedores(conexao: &Connection) -> Resultado<Vec<Fornecedor>> {
    consultar(conexao, "SELECT id, nome, telefone, observacoes, ativo FROM fornecedor", [], |l| {
        Ok(Fornecedor {
            id: l.get(0)?,
            nome: l.get(1)?,
            telefone: l.get(2)?,
            observacoes: l.get(3)?,
            ativo: l.get(4)?,
        })
    })
}

pub fn salvar_fornecedor(conexao: &Connection, f: &Fornecedor) -> Resultado<Id> {
    if f.id == NOVO {
        conexao.execute(
            "INSERT INTO fornecedor (nome, telefone, observacoes) VALUES (?1, ?2, ?3)",
            params![f.nome, f.telefone, f.observacoes],
        )?;
        return Ok(conexao.last_insert_rowid());
    }
    conexao.execute(
        "UPDATE fornecedor SET nome = ?2, telefone = ?3, observacoes = ?4 WHERE id = ?1",
        params![f.id, f.nome, f.telefone, f.observacoes],
    )?;
    Ok(f.id)
}
