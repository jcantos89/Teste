//! Operações iguais em vários cadastros. Os nomes de tabela vêm só dos enums
//! abaixo; nada digitado pelo usuário entra no texto do SQL.

use rusqlite::{Connection, ErrorCode, params};

use super::listar;
use crate::domain::Id;
use crate::erro::Resultado;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cadastro {
    Fornecedor,
    Insumo,
    Produto,
    Cliente,
    Funcionario,
}

impl Cadastro {
    pub fn tabela(self) -> &'static str {
        match self {
            Self::Fornecedor => "fornecedor",
            Self::Insumo => "insumo",
            Self::Produto => "produto",
            Self::Cliente => "cliente",
            Self::Funcionario => "funcionario",
        }
    }
}

/// Listas simples, só com nome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lista {
    CategoriaInsumo,
    CategoriaDespesa,
    CategoriaReceita,
    Tag,
}

impl Lista {
    fn tabela(self) -> &'static str {
        match self {
            Self::CategoriaInsumo => "categoria_insumo",
            Self::CategoriaDespesa => "categoria_despesa",
            Self::CategoriaReceita => "categoria_receita",
            Self::Tag => "tag",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exclusao {
    Excluido,
    /// Tinha histórico, então foi apenas escondido.
    Desativado,
}

pub fn excluir_ou_desativar(conexao: &Connection, cadastro: Cadastro, id: Id) -> Resultado<Exclusao> {
    let tabela = cadastro.tabela();
    match conexao.execute(&format!("DELETE FROM {tabela} WHERE id = ?1"), params![id]) {
        Ok(_) => Ok(Exclusao::Excluido),
        Err(erro) if erro.sqlite_error_code() == Some(ErrorCode::ConstraintViolation) => {
            definir_ativo(conexao, cadastro, id, false)?;
            Ok(Exclusao::Desativado)
        }
        Err(erro) => Err(erro.into()),
    }
}

pub fn definir_ativo(conexao: &Connection, cadastro: Cadastro, id: Id, ativo: bool) -> Resultado<()> {
    let sql = format!("UPDATE {} SET ativo = ?2 WHERE id = ?1", cadastro.tabela());
    conexao.execute(&sql, params![id, ativo])?;
    Ok(())
}

pub fn itens(conexao: &Connection, lista: Lista) -> Resultado<Vec<(Id, String)>> {
    let sql = format!("SELECT id, nome FROM {} ORDER BY id", lista.tabela());
    listar(conexao, &sql, [], |l| Ok((l.get(0)?, l.get(1)?)))
}

pub fn criar_item(conexao: &Connection, lista: Lista, nome: &str) -> Resultado<Id> {
    conexao.execute(&format!("INSERT INTO {} (nome) VALUES (?1)", lista.tabela()), params![nome])?;
    Ok(conexao.last_insert_rowid())
}
