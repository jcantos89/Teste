use chrono::NaiveDate;
use rusqlite::{Connection, Row, params};

use super::listar as consultar;
use crate::domain::Id;
use crate::domain::estoque::{LinhaExtrato, MovimentoEstoque, OrigemMovimento};
use crate::erro::Resultado;

/// Grava o movimento; o saldo do insumo é atualizado pelo gatilho do banco.
pub fn registrar(conexao: &Connection, m: &MovimentoEstoque) -> Resultado<()> {
    let (venda, compra) = match m.origem {
        OrigemMovimento::Manual => (None, None),
        OrigemMovimento::Venda(id) => (Some(id), None),
        OrigemMovimento::Compra(id) => (None, Some(id)),
    };
    conexao.execute(
        "INSERT INTO movimento_estoque
             (insumo_id, data_hora, tipo, quantidade, custo_unitario, venda_id, compra_id, motivo)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![m.insumo_id, m.data_hora, m.tipo, m.quantidade, m.custo_unitario, venda, compra, m.motivo],
    )?;
    Ok(())
}

const COLUNAS: &str =
    "id, insumo_id, data_hora, tipo, quantidade, custo_unitario, venda_id, compra_id, motivo";

fn ler(l: &Row<'_>) -> rusqlite::Result<MovimentoEstoque> {
    let origem = match (l.get(6)?, l.get(7)?) {
        (Some(venda), _) => OrigemMovimento::Venda(venda),
        (None, Some(compra)) => OrigemMovimento::Compra(compra),
        (None, None) => OrigemMovimento::Manual,
    };
    Ok(MovimentoEstoque {
        id: l.get(0)?,
        insumo_id: l.get(1)?,
        data_hora: l.get(2)?,
        tipo: l.get(3)?,
        quantidade: l.get(4)?,
        custo_unitario: l.get(5)?,
        origem,
        motivo: l.get(8)?,
    })
}

pub fn da_venda(conexao: &Connection, venda: Id) -> Resultado<Vec<MovimentoEstoque>> {
    let sql = format!("SELECT {COLUNAS} FROM movimento_estoque WHERE venda_id = ?1 ORDER BY id");
    consultar(conexao, &sql, params![venda], ler)
}

/// Do mais recente para o mais antigo. O saldo considera todo o histórico,
/// inclusive o que veio antes do período. `ate` não entra no resultado.
pub fn extrato(
    conexao: &Connection,
    insumo: Option<Id>,
    de: NaiveDate,
    ate: NaiveDate,
) -> Resultado<Vec<LinhaExtrato>> {
    let sql = format!(
        "SELECT {COLUNAS}, saldo FROM (
             SELECT *, sum(quantidade) OVER (PARTITION BY insumo_id ORDER BY data_hora, id) AS saldo
               FROM movimento_estoque
              WHERE (?1 IS NULL OR insumo_id = ?1) AND data_hora < ?3)
          WHERE data_hora >= ?2
          ORDER BY data_hora DESC, id DESC"
    );
    consultar(conexao, &sql, params![insumo, de, ate], |l| {
        Ok(LinhaExtrato { movimento: ler(l)?, saldo: l.get(9)? })
    })
}
