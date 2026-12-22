use rusqlite::Connection;
use rusqlite_migration::{Error, M, MigrationDefinitionError, Migrations};

use crate::erro::{ErroApp, Resultado, banco_ocupado};

/// Nunca edite uma migração já distribuída: acrescente outra no fim.
const PASSOS: &[M<'static>] = &[
    M::up(include_str!("../../migrations/001_inicial.sql")),
    M::up(include_str!("../../migrations/002_dados_iniciais.sql")),
    M::up(include_str!("../../migrations/003_cadastros.sql")),
    M::up(include_str!("../../migrations/004_percentual_unico.sql")),
    M::up(include_str!("../../migrations/005_fidelidade_e_receitas.sql")),
];

pub const VERSAO_ATUAL: usize = PASSOS.len();

pub fn aplicar(conexao: &mut Connection) -> Resultado<()> {
    Migrations::from_slice(PASSOS).to_latest(conexao).map_err(|erro| match erro {
        Error::MigrationDefinition(MigrationDefinitionError::DatabaseTooFarAhead) => ErroApp::BancoMaisNovo,
        Error::RusqliteError { ref err, .. } if banco_ocupado(err) => ErroApp::BancoOcupado,
        outro => ErroApp::Migracao(outro),
    })
}
