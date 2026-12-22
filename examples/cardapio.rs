//! Gera um banco só com o cardápio dos panfletos, para abrir ou restaurar no programa:
//! `cargo run --example cardapio -- pasta`

use std::path::Path;

use pizzaria_gestor::application::Aplicacao;
use pizzaria_gestor::config::Pastas;

fn main() -> anyhow::Result<()> {
    let pasta = std::env::args_os().nth(1).ok_or_else(|| anyhow::anyhow!("Informe a pasta de destino."))?;
    let mut aplicacao = Aplicacao::iniciar(&Pastas::em(Path::new(&pasta)))?;
    let novos = aplicacao.carregar_cardapio_do_panfleto()?;
    println!(
        "{} produtos e {} insumos em {}",
        novos.produtos,
        novos.insumos,
        aplicacao.caminho_banco().display()
    );
    Ok(())
}
