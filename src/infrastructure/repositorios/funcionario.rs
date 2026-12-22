use chrono::NaiveDate;
use rusqlite::types::Type;
use rusqlite::{Connection, params};

use super::listar as consultar;
use crate::domain::funcionario::{Funcionario, PagamentoFuncionario};
use crate::domain::{Id, NOVO};
use crate::erro::Resultado;

pub fn listar(conexao: &Connection) -> Resultado<Vec<Funcionario>> {
    consultar(
        conexao,
        "SELECT id, nome, funcao, salario_base, data_admissao, vinculo, ativo FROM funcionario",
        [],
        |l| {
            Ok(Funcionario {
                id: l.get(0)?,
                nome: l.get(1)?,
                funcao: l.get(2)?,
                salario_base: l.get(3)?,
                data_admissao: l.get(4)?,
                vinculo: l.get(5)?,
                ativo: l.get(6)?,
            })
        },
    )
}

pub fn salvar(conexao: &Connection, f: &Funcionario) -> Resultado<Id> {
    if f.id == NOVO {
        conexao.execute(
            "INSERT INTO funcionario (nome, funcao, salario_base, data_admissao, vinculo)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![f.nome, f.funcao, f.salario_base, f.data_admissao, f.vinculo],
        )?;
        return Ok(conexao.last_insert_rowid());
    }
    conexao.execute(
        "UPDATE funcionario SET nome = ?2, funcao = ?3, salario_base = ?4, data_admissao = ?5, vinculo = ?6
         WHERE id = ?1",
        params![f.id, f.nome, f.funcao, f.salario_base, f.data_admissao, f.vinculo],
    )?;
    Ok(f.id)
}

pub fn listar_pagamentos(conexao: &Connection, funcionario: Id) -> Resultado<Vec<PagamentoFuncionario>> {
    consultar(
        conexao,
        "SELECT id, funcionario_id, competencia || '-01', data, valor, fgts, inss_patronal, provisao_13
           FROM pagamento_funcionario WHERE funcionario_id = ?1 ORDER BY data DESC, id DESC",
        params![funcionario],
        |l| {
            let competencia: String = l.get(2)?;
            let competencia = NaiveDate::parse_from_str(&competencia, "%Y-%m-%d")
                .map_err(|e| rusqlite::Error::FromSqlConversionFailure(2, Type::Text, Box::new(e)))?;
            Ok(PagamentoFuncionario {
                id: l.get(0)?,
                funcionario_id: l.get(1)?,
                competencia,
                data: l.get(3)?,
                valor: l.get(4)?,
                fgts: l.get(5)?,
                inss_patronal: l.get(6)?,
                provisao_13: l.get(7)?,
            })
        },
    )
}

pub fn inserir_pagamento(conexao: &Connection, p: &PagamentoFuncionario) -> Resultado<Id> {
    conexao.execute(
        "INSERT INTO pagamento_funcionario
             (funcionario_id, competencia, data, valor, fgts, inss_patronal, provisao_13)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            p.funcionario_id,
            p.competencia.format("%Y-%m").to_string(),
            p.data,
            p.valor,
            p.fgts,
            p.inss_patronal,
            p.provisao_13
        ],
    )?;
    Ok(conexao.last_insert_rowid())
}

pub fn excluir_pagamento(conexao: &Connection, id: Id) -> Resultado<()> {
    conexao.execute("DELETE FROM pagamento_funcionario WHERE id = ?1", params![id])?;
    Ok(())
}
