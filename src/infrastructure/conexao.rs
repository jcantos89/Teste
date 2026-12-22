use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, ErrorCode};

use super::migracoes;
use crate::config::criar_pasta;
use crate::erro::{ErroApp, Resultado};

/// Abre o banco, criando pasta, arquivo e tabelas quando necessário.
pub fn abrir(caminho: &Path) -> Resultado<Connection> {
    if let Some(pasta) = caminho.parent() {
        criar_pasta(pasta)?;
    }
    let mut conexao = Connection::open(caminho).map_err(|erro| ErroApp::Arquivo {
        caminho: caminho.to_owned(),
        source: std::io::Error::other(erro),
    })?;
    preparar(&mut conexao).map_err(|erro| match erro {
        ErroApp::Banco(e)
            if matches!(
                e.sqlite_error_code(),
                Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt)
            ) =>
        {
            ErroApp::BancoInvalido(caminho.to_owned())
        }
        outro => outro,
    })?;
    Ok(conexao)
}

pub fn abrir_em_memoria() -> Resultado<Connection> {
    let mut conexao = Connection::open_in_memory()?;
    preparar(&mut conexao)?;
    Ok(conexao)
}

fn preparar(conexao: &mut Connection) -> Resultado<()> {
    conexao.busy_timeout(Duration::from_secs(5))?;
    // Diário em TRUNCATE, e não WAL: com o programa fechado, todos os dados
    // estão em um único arquivo, que o usuário pode copiar com segurança.
    conexao.query_row("PRAGMA journal_mode = TRUNCATE", [], |_| Ok(()))?;
    conexao.pragma_update(None, "synchronous", "FULL")?;
    conexao.pragma_update(None, "foreign_keys", true)?;
    migracoes::aplicar(conexao)
}
