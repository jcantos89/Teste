//! Casos de uso. É a única camada que a interface chama.

mod backup;
pub mod cadastros;
mod clientes;
pub mod comandas;
mod configuracoes;
mod demonstracao;
mod despesas;
mod estoque;
mod fidelidade;
mod financas;
mod funcionarios;
mod impostos;
mod insumos;
pub mod mei;
pub mod painel;
mod panfleto;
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
    pasta_dados: PathBuf,
    demonstracao: bool,
    /// Só os dados fictícios o ajustam, para lançar vendas de dias passados.
    relogio: Option<NaiveDateTime>,
    /// Quantas linhas já tinham mudado nesta sessão quando o último backup foi feito.
    alteracoes_no_backup: u64,
    fila: comandas::Fila,
}

impl Aplicacao {
    pub fn iniciar(pastas: &Pastas) -> Resultado<Self> {
        let config = Config::carregar(&pastas.arquivo_config())?;
        let caminho_banco = pastas.arquivo_banco(&config);
        let conexao = conexao::abrir(&caminho_banco)?;
        let mut aplicacao = Self::nova(conexao, caminho_banco, pastas.dados.clone());
        aplicacao.lancar_recorrentes(aplicacao.hoje())?;
        Ok(aplicacao)
    }

    fn nova(conexao: Connection, caminho_banco: PathBuf, pasta_dados: PathBuf) -> Self {
        Self {
            conexao,
            caminho_banco,
            pasta_dados,
            demonstracao: false,
            relogio: None,
            alteracoes_no_backup: 0,
            fila: comandas::Fila::default(),
        }
    }

    /// Verdadeiro quando os dados abertos são fictícios.
    pub fn demonstracao(&self) -> bool {
        self.demonstracao
    }

    pub fn hoje(&self) -> NaiveDate {
        self.agora().date()
    }

    /// Hora local em segundos inteiros, como as colunas de data e hora exigem.
    fn agora(&self) -> NaiveDateTime {
        let agora = self.relogio.unwrap_or_else(|| Local::now().naive_local());
        agora.with_nanosecond(0).unwrap_or(agora)
    }

    pub fn caminho_banco(&self) -> &Path {
        &self.caminho_banco
    }

    pub fn versao_banco(&self) -> usize {
        migracoes::VERSAO_ATUAL
    }
}
