//! Linux e macOS: um PDF do tamanho do papel, enviado pelo CUPS.

use std::io::Write;
use std::process::{Command, Stdio};

use super::Trabalho;
use crate::erro::{ErroApp, Resultado, invalido};
use crate::infrastructure::pdf;

pub fn listar() -> Resultado<Vec<String>> {
    // Sem o CUPS não há impressora alguma.
    let Ok(saida) = Command::new("lpstat").arg("-e").output() else { return Ok(Vec::new()) };
    Ok(String::from_utf8_lossy(&saida.stdout).lines().map(str::to_owned).collect())
}

pub fn imprimir(impressora: &str, trabalho: &Trabalho) -> Resultado<()> {
    let (arquivo, altura) = pdf::comanda(&trabalho.linhas, trabalho.papel);
    let enviar = || -> std::io::Result<bool> {
        let mut lp = Command::new("lp")
            .args(["-d", impressora, "-t", &trabalho.titulo])
            .args(["-o", &format!("media=Custom.{}x{altura}mm", trabalho.papel.largura())])
            .args(["-o", "print-scaling=none"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()?;
        let escrito = lp.stdin.take().map_or(Ok(()), |mut entrada| entrada.write_all(&arquivo));
        // Esperar mesmo se a escrita falhou: o motivo está no resultado do `lp`.
        let aceito = lp.wait()?.success();
        escrito?;
        Ok(aceito)
    };
    match enviar() {
        Ok(true) => Ok(()),
        Err(erro) if erro.kind() == std::io::ErrorKind::NotFound => {
            invalido("Para imprimir, instale o CUPS e a sua impressora no sistema.")
        }
        _ => Err(ErroApp::Impressao(impressora.to_owned())),
    }
}
