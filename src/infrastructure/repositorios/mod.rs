//! SQL de cada módulo, sempre com consultas parametrizadas.

pub mod cadastro;
pub mod cliente;
pub mod compra;
pub mod configuracao;
pub mod despesa;
pub mod fluxo;
pub mod funcionario;
pub mod insumo;
pub mod log;
pub mod movimento;
pub mod produto;
pub mod receita;
pub mod tributo;
pub mod venda;

use rusqlite::{Connection, Params, Row};

use crate::erro::Resultado;

fn listar<T>(
    conexao: &Connection,
    sql: &str,
    parametros: impl Params,
    ler: impl FnMut(&Row<'_>) -> rusqlite::Result<T>,
) -> Resultado<Vec<T>> {
    let mut consulta = conexao.prepare_cached(sql)?;
    let linhas = consulta.query_map(parametros, ler)?.collect::<Result<_, _>>()?;
    Ok(linhas)
}
