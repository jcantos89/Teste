//! Onde ficam os arquivos do programa. Precisa ser lido antes de abrir o banco,
//! por isso não mora dentro dele.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::erro::{ErroApp, Resultado};

/// Concentra configuração e dados em uma pasta só (uso portátil e testes).
pub const VARIAVEL_PASTA: &str = "PIZZARIA_DIR";
const NOME_PASTA: &str = "PizzariaGestor";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pastas {
    pub configuracao: PathBuf,
    pub dados: PathBuf,
}

impl Pastas {
    /// No Windows, ambas ficam em `%LOCALAPPDATA%\PizzariaGestor`.
    pub fn descobrir() -> Resultado<Self> {
        if let Some(pasta) = std::env::var_os(VARIAVEL_PASTA).filter(|p| !p.is_empty()) {
            return Ok(Self::em(Path::new(&pasta)));
        }
        let configuracao = dirs::config_local_dir().ok_or(ErroApp::PastaDoUsuarioNaoEncontrada)?;
        let dados = dirs::data_local_dir().ok_or(ErroApp::PastaDoUsuarioNaoEncontrada)?;
        Ok(Self { configuracao: configuracao.join(NOME_PASTA), dados: dados.join(NOME_PASTA) })
    }

    pub fn em(pasta: &Path) -> Self {
        Self { configuracao: pasta.to_owned(), dados: pasta.to_owned() }
    }

    pub fn arquivo_config(&self) -> PathBuf {
        self.configuracao.join("config.toml")
    }

    pub fn arquivo_erros(&self) -> PathBuf {
        self.dados.join("erros.log")
    }

    /// Caminho do banco: o do `config.toml` ou o padrão na pasta de dados.
    /// Um caminho relativo parte da pasta do próprio `config.toml`.
    pub fn arquivo_banco(&self, config: &Config) -> PathBuf {
        match &config.caminho_banco {
            Some(caminho) => self.configuracao.join(caminho),
            None => self.dados.join("pizzaria.db"),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub caminho_banco: Option<PathBuf>,
}

impl Config {
    /// Lê o arquivo; se não existir, usa os valores padrão.
    pub fn carregar(arquivo: &Path) -> Resultado<Self> {
        let texto = match fs::read_to_string(arquivo) {
            Ok(texto) => texto,
            Err(erro) if erro.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(erro) => return Err(erro_arquivo(arquivo, erro)),
        };
        // O Bloco de Notas do Windows pode gravar um BOM no início.
        let texto = texto.strip_prefix('\u{feff}').unwrap_or(&texto);
        toml::from_str(texto).map_err(|erro| ErroApp::ConfigInvalida {
            caminho: arquivo.to_owned(),
            detalhe: erro.message().to_owned(),
        })
    }
}

pub fn criar_pasta(pasta: &Path) -> Resultado<()> {
    fs::create_dir_all(pasta).map_err(|erro| erro_arquivo(pasta, erro))
}

fn erro_arquivo(caminho: &Path, source: io::Error) -> ErroApp {
    ErroApp::Arquivo { caminho: caminho.to_owned(), source }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn carregar(conteudo: &str) -> Resultado<Config> {
        let pasta = tempfile::tempdir().unwrap();
        let arquivo = pasta.path().join("config.toml");
        fs::write(&arquivo, conteudo).unwrap();
        Config::carregar(&arquivo)
    }

    #[test]
    fn sem_arquivo_usa_padrao() {
        let pasta = tempfile::tempdir().unwrap();
        let pastas = Pastas::em(pasta.path());
        let config = Config::carregar(&pastas.arquivo_config()).unwrap();
        assert_eq!(pastas.arquivo_banco(&config), pasta.path().join("pizzaria.db"));
    }

    #[test]
    fn aceita_caminho_do_windows_e_bom() {
        let config = carregar("\u{feff}caminho_banco = 'D:\\Loja São João\\pizzaria.db'\r\n").unwrap();
        assert_eq!(config.caminho_banco, Some(PathBuf::from("D:\\Loja São João\\pizzaria.db")));
    }

    #[test]
    fn caminho_relativo_parte_da_pasta_de_configuracao() {
        let pastas = Pastas::em(Path::new("base"));
        let config = Config { caminho_banco: Some("outra/loja.db".into()) };
        assert_eq!(pastas.arquivo_banco(&config), Path::new("base").join("outra/loja.db"));
    }

    #[test]
    fn arquivo_errado_gera_mensagem_clara() {
        // Barra invertida entre aspas duplas é o engano mais provável no Windows.
        for conteudo in ["caminho_banco = \"C:\\Users\\x.db\"", "caminho_bnco = 'x'"] {
            assert!(matches!(carregar(conteudo), Err(ErroApp::ConfigInvalida { .. })), "{conteudo}");
        }
    }
}
