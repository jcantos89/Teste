use std::collections::HashMap;

use chrono::{NaiveDate, NaiveDateTime};
use rusqlite::types::Value;
use rusqlite::{Connection, params, params_from_iter};

use super::listar as consultar;
use crate::domain::Id;
use crate::domain::dinheiro::Dinheiro;
use crate::domain::venda::{HistoricoCliente, RecebimentoFiado, Sabor, StatusVenda, Venda, VendaItem};
use crate::erro::Resultado;

#[derive(Debug, Clone, Copy)]
pub enum Filtro {
    /// `ate` não entra no resultado.
    Periodo {
        de: NaiveDate,
        ate: NaiveDate,
    },
    Cliente(Id),
    Venda(Id),
    FiadoEmAberto,
}

const RECEBIDO: &str = "(SELECT coalesce(sum(r.valor), 0) FROM recebimento_fiado r WHERE r.venda_id = v.id)";

impl Filtro {
    fn sql(self) -> (String, Vec<Value>) {
        match self {
            Self::Periodo { de, ate } => (
                "v.data_hora >= ?1 AND v.data_hora < ?2".to_owned(),
                vec![Value::Text(de.to_string()), Value::Text(ate.to_string())],
            ),
            Self::Cliente(id) => ("v.cliente_id = ?1".to_owned(), vec![Value::Integer(id)]),
            Self::Venda(id) => ("v.id = ?1".to_owned(), vec![Value::Integer(id)]),
            Self::FiadoEmAberto => (
                format!("v.forma_pagamento = 'fiado' AND v.status = 'concluida' AND v.total > {RECEBIDO}"),
                Vec::new(),
            ),
        }
    }
}

/// Da mais recente para a mais antiga, com itens e sabores.
pub fn listar(conexao: &Connection, filtro: Filtro) -> Resultado<Vec<Venda>> {
    let (onde, valores) = filtro.sql();

    let mut sabores: HashMap<Id, Vec<Sabor>> = HashMap::new();
    let sql = format!(
        "SELECT s.venda_item_id, s.produto_id, s.fracao
           FROM venda_item_sabor s JOIN venda_item i ON i.id = s.venda_item_id JOIN venda v ON v.id = i.venda_id
          WHERE {onde} ORDER BY s.id"
    );
    for (item, sabor) in consultar(conexao, &sql, params_from_iter(&valores), |l| {
        Ok((l.get::<_, Id>(0)?, Sabor { produto_id: l.get(1)?, fracao: l.get(2)? }))
    })? {
        sabores.entry(item).or_default().push(sabor);
    }

    let mut itens: HashMap<Id, Vec<VendaItem>> = HashMap::new();
    let sql = format!(
        "SELECT i.id, i.venda_id, i.produto_id, i.descricao, i.quantidade, i.preco_unitario, i.custo_unitario, i.brinde
           FROM venda_item i JOIN venda v ON v.id = i.venda_id
          WHERE {onde} ORDER BY i.id"
    );
    for (venda, item) in consultar(conexao, &sql, params_from_iter(&valores), |l| {
        let item = VendaItem {
            produto_id: l.get(2)?,
            descricao: l.get(3)?,
            quantidade: l.get(4)?,
            preco_unitario: l.get(5)?,
            custo_unitario: l.get(6)?,
            brinde: l.get(7)?,
            sabores: sabores.remove(&l.get(0)?).unwrap_or_default(),
        };
        Ok((l.get::<_, Id>(1)?, item))
    })? {
        itens.entry(venda).or_default().push(item);
    }

    let sql = format!(
        "SELECT v.id, v.data_hora, v.canal, v.cliente_id, v.forma_pagamento, v.desconto, v.taxa_entrega,
                v.total, v.cancelada_em, v.motivo_cancelamento
           FROM venda v WHERE {onde} ORDER BY v.data_hora DESC, v.id DESC"
    );
    consultar(conexao, &sql, params_from_iter(&valores), |l| {
        let id = l.get(0)?;
        Ok(Venda {
            id,
            data_hora: l.get(1)?,
            canal: l.get(2)?,
            cliente_id: l.get(3)?,
            forma_pagamento: l.get(4)?,
            desconto: l.get(5)?,
            taxa_entrega: l.get(6)?,
            total: l.get(7)?,
            status: match l.get(8)? {
                Some(em) => StatusVenda::Cancelada { em, motivo: l.get(9)? },
                None => StatusVenda::Concluida,
            },
            itens: itens.remove(&id).unwrap_or_default(),
        })
    })
}

pub fn inserir(conexao: &Connection, v: &Venda) -> Resultado<Id> {
    conexao.execute(
        "INSERT INTO venda (data_hora, canal, cliente_id, forma_pagamento, desconto, taxa_entrega, total)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![v.data_hora, v.canal, v.cliente_id, v.forma_pagamento, v.desconto, v.taxa_entrega, v.total],
    )?;
    let venda = conexao.last_insert_rowid();
    for i in &v.itens {
        conexao.execute(
            "INSERT INTO venda_item (venda_id, produto_id, descricao, quantidade, preco_unitario, custo_unitario, brinde)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![venda, i.produto_id, i.descricao, i.quantidade, i.preco_unitario, i.custo_unitario, i.brinde],
        )?;
        let item = conexao.last_insert_rowid();
        for s in &i.sabores {
            conexao.execute(
                "INSERT INTO venda_item_sabor (venda_item_id, produto_id, fracao) VALUES (?1, ?2, ?3)",
                params![item, s.produto_id, s.fracao],
            )?;
        }
    }
    Ok(venda)
}

/// Falso se a venda não existe ou já estava cancelada.
pub fn cancelar(conexao: &Connection, id: Id, quando: NaiveDateTime, motivo: &str) -> Resultado<bool> {
    let alteradas = conexao.execute(
        "UPDATE venda SET status = 'cancelada', cancelada_em = ?2, motivo_cancelamento = ?3
          WHERE id = ?1 AND status = 'concluida'",
        params![id, quando, motivo],
    )?;
    Ok(alteradas == 1)
}

pub fn recebido(conexao: &Connection, venda: Id) -> Resultado<Dinheiro> {
    let sql = format!("SELECT {RECEBIDO} FROM venda v WHERE v.id = ?1");
    Ok(conexao.query_row(&sql, params![venda], |l| l.get(0))?)
}

pub fn inserir_recebimento(conexao: &Connection, r: &RecebimentoFiado) -> Resultado<Id> {
    conexao.execute(
        "INSERT INTO recebimento_fiado (venda_id, data, valor, forma_pagamento) VALUES (?1, ?2, ?3, ?4)",
        params![r.venda_id, r.data, r.valor, r.forma_pagamento],
    )?;
    Ok(conexao.last_insert_rowid())
}

/// `desde` é o início do período da regra de fidelidade.
pub fn historico_por_cliente(
    conexao: &Connection,
    desde: NaiveDate,
) -> Resultado<HashMap<Id, HistoricoCliente>> {
    let linhas = consultar(
        conexao,
        "SELECT v.cliente_id, count(*), sum(v.total), max(v.data_hora),
                sum(v.total > 0 AND v.data_hora >= ?1),
                b.ultimo,
                sum(v.total > 0 AND (b.ultimo IS NULL OR v.data_hora > b.ultimo))
           FROM venda v
           LEFT JOIN (SELECT x.cliente_id AS id, max(x.data_hora) AS ultimo
                        FROM venda x JOIN venda_item i ON i.venda_id = x.id
                       WHERE i.brinde = 1 AND x.status = 'concluida' GROUP BY x.cliente_id) b
                  ON b.id = v.cliente_id
          WHERE v.cliente_id IS NOT NULL AND v.status = 'concluida' GROUP BY v.cliente_id",
        params![desde.to_string()],
        |l| {
            Ok((
                l.get(0)?,
                HistoricoCliente {
                    pedidos: l.get::<_, u32>(1)? as usize,
                    total: l.get(2)?,
                    ultima: l.get(3)?,
                    recentes: l.get::<_, u32>(4)? as usize,
                    ultimo_brinde: l.get(5)?,
                    desde_o_brinde: l.get::<_, u32>(6)? as usize,
                },
            ))
        },
    )?;
    Ok(linhas.into_iter().collect())
}
