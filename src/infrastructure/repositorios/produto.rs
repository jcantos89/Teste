use std::collections::HashMap;

use rusqlite::{Connection, params};

use super::listar as consultar;
use crate::domain::dinheiro::Dinheiro;
use crate::domain::produto::{CategoriaProduto, Componente, FichaItem, Produto};
use crate::domain::quantidade::CustoUnitario;
use crate::domain::{Id, NOVO};
use crate::erro::Resultado;

pub fn categorias(conexao: &Connection) -> Resultado<Vec<CategoriaProduto>> {
    consultar(
        conexao,
        "SELECT id, nome, tipo, bebida_alcoolica FROM categoria_produto ORDER BY id",
        [],
        |l| {
            Ok(CategoriaProduto {
                id: l.get(0)?,
                nome: l.get(1)?,
                tipo: l.get(2)?,
                bebida_alcoolica: l.get(3)?,
            })
        },
    )
}

pub fn criar_categoria(conexao: &Connection, c: &CategoriaProduto) -> Resultado<Id> {
    conexao.execute(
        "INSERT INTO categoria_produto (nome, tipo, bebida_alcoolica) VALUES (?1, ?2, ?3)",
        params![c.nome, c.tipo, c.bebida_alcoolica],
    )?;
    Ok(conexao.last_insert_rowid())
}

pub fn listar(conexao: &Connection) -> Resultado<Vec<Produto>> {
    let mut fichas: HashMap<Id, Vec<FichaItem>> = HashMap::new();
    let linhas = consultar(
        conexao,
        "SELECT produto_id, insumo_id, componente_id, quantidade FROM ficha_item ORDER BY id",
        [],
        |l| {
            let componente = match l.get::<_, Option<Id>>(1)? {
                Some(insumo) => Componente::Insumo(insumo),
                None => Componente::Produto(l.get(2)?),
            };
            Ok((l.get::<_, Id>(0)?, FichaItem { componente, quantidade: l.get(3)? }))
        },
    )?;
    for (produto, item) in linhas {
        fichas.entry(produto).or_default().push(item);
    }
    let mut produtos = consultar(
        conexao,
        "SELECT id, nome, categoria_id, tamanho, margem_desejada, preco_venda, preco_manual, custo_revisado, ativo
           FROM produto",
        [],
        |l| {
            Ok(Produto {
                id: l.get(0)?,
                nome: l.get(1)?,
                categoria_id: l.get(2)?,
                tamanho: l.get(3)?,
                margem_desejada: l.get(4)?,
                preco_venda: l.get(5)?,
                preco_manual: l.get(6)?,
                custo_revisado: l.get(7)?,
                ativo: l.get(8)?,
                ficha: Vec::new(),
            })
        },
    )?;
    for produto in &mut produtos {
        produto.ficha = fichas.remove(&produto.id).unwrap_or_default();
    }
    Ok(produtos)
}

/// Grava o produto e troca a ficha inteira pela nova.
pub fn salvar(conexao: &Connection, p: &Produto) -> Resultado<Id> {
    let id = if p.id == NOVO {
        conexao.execute(
            "INSERT INTO produto (nome, categoria_id, tamanho, margem_desejada, preco_venda, preco_manual, custo_revisado)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                p.nome,
                p.categoria_id,
                p.tamanho,
                p.margem_desejada,
                p.preco_venda,
                p.preco_manual,
                p.custo_revisado
            ],
        )?;
        conexao.last_insert_rowid()
    } else {
        conexao.execute(
            "UPDATE produto SET nome = ?2, categoria_id = ?3, tamanho = ?4, margem_desejada = ?5,
                 preco_venda = ?6, preco_manual = ?7, custo_revisado = ?8
             WHERE id = ?1",
            params![
                p.id,
                p.nome,
                p.categoria_id,
                p.tamanho,
                p.margem_desejada,
                p.preco_venda,
                p.preco_manual,
                p.custo_revisado
            ],
        )?;
        p.id
    };
    conexao.execute("DELETE FROM ficha_item WHERE produto_id = ?1", params![id])?;
    for item in &p.ficha {
        let (insumo, componente) = match item.componente {
            Componente::Insumo(i) => (Some(i), None),
            Componente::Produto(c) => (None, Some(c)),
        };
        conexao.execute(
            "INSERT INTO ficha_item (produto_id, insumo_id, componente_id, quantidade) VALUES (?1, ?2, ?3, ?4)",
            params![id, insumo, componente, item.quantidade],
        )?;
    }
    Ok(id)
}

pub fn revisar_preco(
    conexao: &Connection,
    id: Id,
    preco: Dinheiro,
    manual: bool,
    custo: CustoUnitario,
) -> Resultado<()> {
    conexao.execute(
        "UPDATE produto SET preco_venda = ?2, preco_manual = ?3, custo_revisado = ?4 WHERE id = ?1",
        params![id, preco, manual, custo],
    )?;
    Ok(())
}

/// Nomes dos produtos ativos cuja ficha usa o componente.
pub fn que_usam(conexao: &Connection, componente: Componente) -> Resultado<Vec<String>> {
    let (coluna, id) = match componente {
        Componente::Insumo(id) => ("insumo_id", id),
        Componente::Produto(id) => ("componente_id", id),
    };
    let sql = format!(
        "SELECT p.nome FROM ficha_item f JOIN produto p ON p.id = f.produto_id
          WHERE f.{coluna} = ?1 AND p.ativo = 1 ORDER BY p.nome"
    );
    consultar(conexao, &sql, params![id], |l| l.get(0))
}
