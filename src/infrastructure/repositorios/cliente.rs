use std::collections::HashMap;

use rusqlite::{Connection, params};

use super::listar as consultar;
use crate::domain::cliente::{Cliente, Tag};
use crate::domain::{Id, NOVO};
use crate::erro::Resultado;

pub fn listar(conexao: &Connection) -> Resultado<Vec<Cliente>> {
    let mut tags: HashMap<Id, Vec<Tag>> = HashMap::new();
    let linhas = consultar(
        conexao,
        "SELECT ct.cliente_id, t.id, t.nome FROM cliente_tag ct JOIN tag t ON t.id = ct.tag_id ORDER BY t.id",
        [],
        |l| Ok((l.get::<_, Id>(0)?, Tag { id: l.get(1)?, nome: l.get(2)? })),
    )?;
    for (cliente, tag) in linhas {
        tags.entry(cliente).or_default().push(tag);
    }
    let mut clientes = consultar(
        conexao,
        "SELECT id, nome, telefone, endereco, bairro, aniversario, observacoes, ativo, fiel FROM cliente",
        [],
        |l| {
            Ok(Cliente {
                id: l.get(0)?,
                nome: l.get(1)?,
                telefone: l.get(2)?,
                endereco: l.get(3)?,
                bairro: l.get(4)?,
                aniversario: l.get(5)?,
                observacoes: l.get(6)?,
                ativo: l.get(7)?,
                fiel: l.get(8)?,
                tags: Vec::new(),
            })
        },
    )?;
    for cliente in &mut clientes {
        cliente.tags = tags.remove(&cliente.id).unwrap_or_default();
    }
    Ok(clientes)
}

pub fn salvar(conexao: &Connection, c: &Cliente) -> Resultado<Id> {
    let id = if c.id == NOVO {
        conexao.execute(
            "INSERT INTO cliente (nome, telefone, endereco, bairro, aniversario, observacoes, fiel)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![c.nome, c.telefone, c.endereco, c.bairro, c.aniversario, c.observacoes, c.fiel],
        )?;
        conexao.last_insert_rowid()
    } else {
        conexao.execute(
            "UPDATE cliente SET nome = ?2, telefone = ?3, endereco = ?4, bairro = ?5, aniversario = ?6,
                 observacoes = ?7, fiel = ?8
             WHERE id = ?1",
            params![c.id, c.nome, c.telefone, c.endereco, c.bairro, c.aniversario, c.observacoes, c.fiel],
        )?;
        c.id
    };
    conexao.execute("DELETE FROM cliente_tag WHERE cliente_id = ?1", params![id])?;
    for tag in &c.tags {
        conexao
            .execute("INSERT INTO cliente_tag (cliente_id, tag_id) VALUES (?1, ?2)", params![id, tag.id])?;
    }
    Ok(id)
}
