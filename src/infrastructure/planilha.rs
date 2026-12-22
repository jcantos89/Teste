//! Arquivos CSV que o Excel em português abre com um clique duplo.

use std::path::Path;

use crate::domain::dinheiro::Dinheiro;
use crate::erro::{ErroApp, Resultado};

pub struct Planilha {
    pub cabecalho: &'static [&'static str],
    pub linhas: Vec<Vec<String>>,
}

impl Planilha {
    pub fn gravar(&self, caminho: &Path) -> Resultado<()> {
        self.bytes()
            .and_then(|bytes| std::fs::write(caminho, bytes))
            .map_err(|source| ErroApp::Arquivo { caminho: caminho.to_owned(), source })
    }

    fn bytes(&self) -> std::io::Result<Vec<u8>> {
        // Sem o BOM, o Excel troca os acentos; e em português ele separa colunas por ";".
        let mut escritor = csv::WriterBuilder::new()
            .delimiter(b';')
            .terminator(csv::Terminator::CRLF)
            .from_writer("\u{feff}".as_bytes().to_vec());
        escritor.write_record(self.cabecalho)?;
        for linha in &self.linhas {
            escritor.write_record(linha)?;
        }
        escritor.into_inner().map_err(|erro| erro.into_error())
    }
}

/// Texto livre. Um nome iniciado por "=" seria executado como fórmula pelo Excel.
pub fn texto(valor: &str) -> String {
    if valor.starts_with(['=', '+', '-', '@', '\t', '\r']) { format!("'{valor}") } else { valor.to_owned() }
}

/// "1234,50", sem "R$" nem ponto de milhar, para o Excel reconhecer como número.
pub fn valor(valor: Dinheiro) -> String {
    let centavos = valor.centavos();
    let sinal = if centavos < 0 { "-" } else { "" };
    let absoluto = centavos.unsigned_abs();
    format!("{sinal}{},{:02}", absoluto / 100, absoluto % 100)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn abre_no_excel_e_protege_textos() {
        let planilha = Planilha {
            cabecalho: &["Nome", "Valor"],
            linhas: vec![
                vec![texto("João; \"Zé\""), valor(Dinheiro::de_centavos(-123_405))],
                vec![texto("=1+1"), valor(Dinheiro::ZERO)],
            ],
        };
        let conteudo = String::from_utf8(planilha.bytes().unwrap()).unwrap();
        assert_eq!(conteudo, "\u{feff}Nome;Valor\r\n\"João; \"\"Zé\"\"\";-1234,05\r\n'=1+1;0,00\r\n");
    }
}
