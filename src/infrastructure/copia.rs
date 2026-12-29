//! Cópia do banco para outro arquivo e de volta.

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

use rusqlite::backup::Progress;
use rusqlite::{Connection, MAIN_DB, OpenFlags};

use super::conexao;
use crate::domain::backup::ResumoDosDados;
use crate::erro::{ErroApp, Resultado, invalido};

const SEM_PROGRESSO: Option<fn(Progress)> = None;

fn com_final(caminho: &Path, sufixo: &str) -> PathBuf {
    let mut nome = OsString::from(caminho);
    nome.push(sufixo);
    nome.into()
}

/// Apaga um banco temporário e o diário dele. Um diário esquecido por uma queda
/// de energia seria aplicado pelo SQLite ao próximo arquivo de mesmo nome.
pub fn apagar_temporario(caminho: &Path) -> io::Result<()> {
    for arquivo in [caminho, &com_final(caminho, "-journal")] {
        match fs::remove_file(arquivo) {
            Err(erro) if erro.kind() != io::ErrorKind::NotFound => return Err(erro),
            _ => {}
        }
    }
    Ok(())
}

/// Copia o banco em uso para `destino`. O arquivo só recebe o nome final depois
/// de conferido: uma cópia interrompida nunca se passa por backup.
pub fn copiar(banco: &Connection, destino: &Path) -> Resultado<()> {
    let parcial = com_final(destino, ".parcial");
    let resultado = gravar(banco, &parcial, destino);
    if resultado.is_err() {
        // Se nem apagar for possível, o próximo backup tenta de novo.
        let _ = apagar_temporario(&parcial);
    }
    resultado.map_err(|source| ErroApp::Backup { caminho: destino.to_owned(), source })
}

fn gravar(banco: &Connection, parcial: &Path, destino: &Path) -> io::Result<()> {
    apagar_temporario(parcial)?;
    banco.backup(MAIN_DB, parcial, SEM_PROGRESSO).map_err(io::Error::other)?;
    let copia =
        Connection::open_with_flags(parcial, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(io::Error::other)?;
    if !integro(&copia).map_err(io::Error::other)? {
        return Err(io::Error::other("a cópia não passou na conferência"));
    }
    drop(copia);
    // Sem isto, tirar o pendrive logo depois poderia deixar o arquivo incompleto.
    OpenOptions::new().write(true).open(parcial)?.sync_all()?;
    fs::rename(parcial, destino)
}

fn integro(banco: &Connection) -> rusqlite::Result<bool> {
    let resposta: String = banco.query_row("PRAGMA integrity_check(1)", [], |l| l.get(0))?;
    Ok(resposta == "ok" && !banco.prepare("PRAGMA foreign_key_check")?.exists([])?)
}

/// Troca todo o conteúdo de `banco` pelo de `origem`. O arquivo é copiado,
/// conferido e atualizado à parte; se algo falhar, `banco` fica como estava.
/// `antes` recebe a cópia já pronta, logo antes da troca.
pub fn restaurar(
    banco: &mut Connection,
    caminho_banco: &Path,
    origem: &Path,
    antes: impl FnOnce(&Connection, &Connection) -> Resultado<()>,
) -> Resultado<()> {
    let rascunho = com_final(caminho_banco, ".restaurando");
    let resultado = preparar_e_trocar(banco, &rascunho, origem, antes);
    // Sobra inofensiva: a próxima restauração escreve por cima.
    let _ = apagar_temporario(&rascunho);
    resultado
}

fn preparar_e_trocar(
    banco: &mut Connection,
    rascunho: &Path,
    origem: &Path,
    antes: impl FnOnce(&Connection, &Connection) -> Resultado<()>,
) -> Resultado<()> {
    // `fs::copy` levaria junto o atributo "somente leitura" do arquivo.
    let copiar = || -> io::Result<()> {
        apagar_temporario(rascunho)?;
        let mut destino = File::create(rascunho)?;
        io::copy(&mut File::open(origem)?, &mut destino)?;
        Ok(())
    };
    copiar().map_err(|source| ErroApp::Arquivo { caminho: origem.to_owned(), source })?;
    if !e_do_programa(rascunho) {
        return invalido("Este arquivo não é um backup do Pizzaria Gestor.");
    }
    let copia = conexao::abrir(rascunho)?;
    if !integro(&copia)? {
        return Err(ErroApp::BancoInvalido(origem.to_owned()));
    }
    antes(banco, &copia)?;
    drop(copia);
    banco.restore(MAIN_DB, rascunho, SEM_PROGRESSO)?;
    Ok(())
}

/// Lê o resumo de um arquivo sem alterá-lo.
pub fn resumo_do_arquivo(arquivo: &Path) -> Resultado<ResumoDosDados> {
    if let Err(source) = File::open(arquivo) {
        return Err(ErroApp::Arquivo { caminho: arquivo.to_owned(), source });
    }
    if !e_do_programa(arquivo) {
        return invalido("Este arquivo não tem dados do Pizzaria Gestor.");
    }
    resumo(&Connection::open_with_flags(arquivo, OpenFlags::SQLITE_OPEN_READ_ONLY)?)
}

/// Só usa tabelas e colunas da primeira versão, para servir a arquivos antigos.
pub fn resumo(banco: &Connection) -> Resultado<ResumoDosDados> {
    Ok(banco.query_row(
        "SELECT coalesce((SELECT valor FROM configuracao WHERE chave = 'nome_estabelecimento'), ''),
                (SELECT count(*) FROM produto WHERE ativo = 1),
                (SELECT count(*) FROM cliente WHERE ativo = 1),
                (SELECT count(*) FROM venda),
                (SELECT max(data_hora) FROM venda)",
        [],
        |l| {
            Ok(ResumoDosDados {
                estabelecimento: l.get(0)?,
                produtos: l.get(1)?,
                clientes: l.get(2)?,
                vendas: l.get(3)?,
                ultima_venda: l.get(4)?,
            })
        },
    )?)
}

/// Sem esta conferência, um banco qualquer (ou vazio) receberia as tabelas do
/// programa e pareceria um backup sem dados.
fn e_do_programa(arquivo: &Path) -> bool {
    let conferir = || -> rusqlite::Result<bool> {
        let banco = Connection::open_with_flags(arquivo, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let versao: i64 = banco.query_row("PRAGMA user_version", [], |l| l.get(0))?;
        let tabelas: i64 = banco.query_row(
            "SELECT count(*) FROM sqlite_master
              WHERE type = 'table' AND name IN ('configuracao', 'venda', 'insumo', 'tributo_config')",
            [],
            |l| l.get(0),
        )?;
        Ok(versao > 0 && tabelas == 4)
    };
    conferir().unwrap_or(false)
}
