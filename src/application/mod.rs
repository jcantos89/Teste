//! Casos de uso. É a única camada que a interface chama.

mod configuracoes;

use std::path::{Path, PathBuf};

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
        Ok(Self { conexao, caminho_banco })
    }

    pub fn caminho_banco(&self) -> &Path {
        &self.caminho_banco
    }

    pub fn versao_banco(&self) -> usize {
        migracoes::VERSAO_ATUAL
    }
}
