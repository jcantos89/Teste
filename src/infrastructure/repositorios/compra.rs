use std::collections::HashMap;

use chrono::{NaiveDate, NaiveDateTime};
use rusqlite::{Connection, params};

use super::listar as consultar;
use crate::domain::Id;
use crate::domain::insumo::{Compra, CompraItem};
use crate::domain::quantidade::CustoUnitario;
use crate::erro::Resultado;

pub fn listar(conexao: &Connection) -> Resultado<Vec<Compra>> {
    let mut itens: HashMap<Id, Vec<CompraItem>> = HashMap::new();
    let linhas = consultar(
        conexao,
        "SELECT compra_id, insumo_id, quantidade, valor_total FROM compra_item ORDER BY id",
        [],
        |l| {
            let item = CompraItem { insumo_id: l.get(1)?, quantidade: l.get(2)?, valor_total: l.get(3)? };
            Ok((l.get::<_, Id>(0)?, item))
        },
    )?;
    for (compra, item) in linhas {
        itens.entry(compra).or_default().push(item);
    }
    let mut compras = consultar(
        conexao,
        "SELECT id, data, fornecedor_id, total, forma_pagamento, vencimento, pago_em, cancelada_em, observacoes
           FROM compra ORDER BY data DESC, id DESC",
        [],
        |l| {
            Ok(Compra {
                id: l.get(0)?,
                data: l.get(1)?,
                fornecedor_id: l.get(2)?,
                total: l.get(3)?,
                forma_pagamento: l.get(4)?,
                vencimento: l.get(5)?,
                pago_em: l.get(6)?,
                cancelada_em: l.get(7)?,
                observacoes: l.get(8)?,
                itens: Vec::new(),
            })
        },
    )?;
    for compra in &mut compras {
        compra.itens = itens.remove(&compra.id).unwrap_or_default();
    }
    Ok(compras)
}

pub fn inserir(conexao: &Connection, c: &Compra) -> Resultado<Id> {
    conexao.execute(
        "INSERT INTO compra (data, fornecedor_id, total, forma_pagamento, vencimento, pago_em, observacoes)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![c.data, c.fornecedor_id, c.total, c.forma_pagamento, c.vencimento, c.pago_em, c.observacoes],
    )?;
    let id = conexao.last_insert_rowid();
    for item in &c.itens {
        conexao.execute(
            "INSERT INTO compra_item (compra_id, insumo_id, quantidade, valor_total) VALUES (?1, ?2, ?3, ?4)",
            params![id, item.insumo_id, item.quantidade, item.valor_total],
        )?;
    }
    Ok(id)
}

pub fn definir_pagamento(conexao: &Connection, id: Id, pago_em: Option<NaiveDate>) -> Resultado<()> {
    conexao.execute(
        "UPDATE compra SET pago_em = ?2 WHERE id = ?1 AND cancelada_em IS NULL",
        params![id, pago_em],
    )?;
    Ok(())
}

/// Falso se a compra não existe ou já estava cancelada.
pub fn cancelar(conexao: &Connection, id: Id, quando: NaiveDateTime) -> Resultado<bool> {
    let alteradas = conexao.execute(
        "UPDATE compra SET cancelada_em = ?2 WHERE id = ?1 AND cancelada_em IS NULL",
        params![id, quando],
    )?;
    Ok(alteradas == 1)
}

/// Custo da compra válida mais recente do insumo.
pub fn ultimo_custo(conexao: &Connection, insumo: Id) -> Resultado<Option<CustoUnitario>> {
    let ultima = consultar(
        conexao,
        "SELECT i.valor_total, i.quantidade
           FROM compra_item i JOIN compra c ON c.id = i.compra_id
          WHERE i.insumo_id = ?1 AND c.cancelada_em IS NULL
          ORDER BY c.data DESC, c.id DESC, i.id DESC LIMIT 1",
        params![insumo],
        |l| Ok(CustoUnitario::da_compra(l.get(0)?, l.get(1)?)),
    )?;
    Ok(ultima.into_iter().next().flatten())
}
