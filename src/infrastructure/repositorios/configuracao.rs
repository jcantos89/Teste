use rusqlite::{Connection, OptionalExtension, params};

use crate::erro::Resultado;

pub fn ler(conexao: &Connection, chave: &str) -> Resultado<Option<String>> {
    let valor = conexao
        .query_row("SELECT valor FROM configuracao WHERE chave = ?1", params![chave], |linha| linha.get(0))
        .optional()?;
    Ok(valor)
}

pub fn gravar(conexao: &Connection, chave: &str, valor: &str) -> Resultado<()> {
    conexao.execute(
        "INSERT INTO configuracao (chave, valor) VALUES (?1, ?2)
         ON CONFLICT (chave) DO UPDATE SET valor = excluded.valor",
        params![chave, valor],
    )?;
    Ok(())
}
