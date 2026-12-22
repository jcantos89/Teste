use rusqlite::{Connection, params};

use crate::domain::estoque::{MovimentoEstoque, OrigemMovimento};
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
