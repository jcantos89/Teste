//! Casos de uso. É a única camada que a interface chama.

pub mod cadastros;
mod clientes;
mod configuracoes;
mod despesas;
mod estoque;
mod financas;
mod funcionarios;
mod impostos;
mod insumos;
pub mod painel;
pub mod produtos;
pub mod relatorios;
pub mod vendas;

use std::path::{Path, PathBuf};

use chrono::{Local, NaiveDate, NaiveDateTime, Timelike};
use rusqlite::Connection;

use crate::config::{Config, Pastas};
use crate::erro::Resultado;
use crate::infrastructure::{conexao, migracoes};

pub struct Aplicacao {
    conexao: Connection,
    caminho_banco: PathBuf,
}

impl Aplicacao {
    pub fn iniciar(pastas: &Pastas) -> Resultado<Self> {
        let config = Config::carregar(&pastas.arquivo_config())?;
        let caminho_banco = pastas.arquivo_banco(&config);
        let conexao = conexao::abrir(&caminho_banco)?;
        let mut aplicacao = Self { conexao, caminho_banco };
        aplicacao.lancar_recorrentes(aplicacao.hoje())?;
        Ok(aplicacao)
    }

    pub fn hoje(&self) -> NaiveDate {
        Local::now().date_naive()
    }

    /// Hora local em segundos inteiros, como as colunas de data e hora exigem.
    fn agora(&self) -> NaiveDateTime {
        let agora = Local::now().naive_local();
        agora.with_nanosecond(0).unwrap_or(agora)
    }

    pub fn caminho_banco(&self) -> &Path {
        &self.caminho_banco
    }

    pub fn versao_banco(&self) -> usize {
        migracoes::VERSAO_ATUAL
    }
}
