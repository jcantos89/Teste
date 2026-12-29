//! Envio da comanda para uma impressora instalada no sistema.

#[cfg(not(windows))]
mod cups;
#[cfg(windows)]
mod windows;

#[cfg(not(windows))]
use cups as sistema;
#[cfg(windows)]
use windows as sistema;

use crate::domain::comanda::{Linha, Papel};
use crate::erro::Resultado;

pub struct Trabalho {
    /// Nome mostrado na fila de impressão.
    pub titulo: String,
    pub linhas: Vec<Linha>,
    pub papel: Papel,
}

/// O sistema de impressão. Os testes usam outro, que não gasta papel.
#[derive(Clone, Copy)]
pub struct Impressoras {
    pub listar: fn() -> Resultado<Vec<String>>,
    /// Pode demorar; chamar fora da linha principal.
    pub imprimir: fn(&str, &Trabalho) -> Resultado<()>,
}

pub const DO_SISTEMA: Impressoras = Impressoras { listar: sistema::listar, imprimir: sistema::imprimir };
