// Sem a janela preta do console no Windows; em debug ela é útil.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{Context, bail};
use pizzaria_gestor::application::Aplicacao;
use pizzaria_gestor::config::Pastas;
use pizzaria_gestor::ui;

fn main() -> ExitCode {
    match executar() {
        Ok(()) => ExitCode::SUCCESS,
        Err(erro) => {
            // Sem console, esta caixa é a única forma de o usuário saber o que houve.
            eprintln!("{erro:?}");
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title("Pizzaria Gestor")
                .set_description(erro.to_string())
                .show();
            ExitCode::FAILURE
        }
    }
}

fn executar() -> anyhow::Result<()> {
    let pastas = Pastas::descobrir()?;
    registrar_falhas(pastas.arquivo_erros());
    let aplicacao = match std::env::args_os().nth(1) {
        None => Aplicacao::iniciar(&pastas)?,
        Some(opcao) if opcao == "--demo" => Aplicacao::iniciar_demonstracao(&pastas)?,
        Some(outra) => bail!(
            "Opção desconhecida: {}.\n\nUse --demo para abrir uma pizzaria fictícia, ou nenhuma opção para abrir os seus dados.",
            outra.display()
        ),
    };
    ui::executar(aplicacao)
        .context("Não foi possível abrir a janela do programa. Atualize o driver de vídeo e tente de novo.")
}

/// Grava falhas inesperadas em arquivo, para que possam ser enviadas ao suporte.
fn registrar_falhas(arquivo: PathBuf) {
    let padrao = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |falha| {
        if let Ok(mut saida) = OpenOptions::new().create(true).append(true).open(&arquivo) {
            let quando = chrono::Local::now().format("%d/%m/%Y %H:%M:%S");
            // Se nem o registro puder ser gravado, não há mais o que fazer.
            let _ = writeln!(saida, "[{quando}] {falha}");
        }
        padrao(falha);
    }));
}
