//! Erros com mensagens que podem ser mostradas ao usuário final.

use std::path::PathBuf;

use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErroNumero {
    #[error("Preencha este campo.")]
    Vazio,
    #[error("Digite um número válido, como 12,50.")]
    Invalido,
    #[error("Use no máximo {0} casas depois da vírgula.")]
    CasasDemais(usize),
    #[error("Este número é grande demais.")]
    GrandeDemais,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ErroData {
    #[error("Informe a data.")]
    Vazia,
    #[error("Use o formato dd/mm/aaaa.")]
    Invalida,
    #[error("Esta data não existe no calendário.")]
    Inexistente,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ErroPreco {
    #[error("A margem deve ficar entre 0% e 99,99%.")]
    MargemInvalida,
    #[error("Um produto não pode conter a si mesmo, nem por meio de outro produto.")]
    Ciclo,
    #[error("A ficha técnica usa um item que não existe mais.")]
    ItemInexistente,
    #[error("O custo calculado é grande demais. Confira as quantidades da ficha.")]
    CustoAltoDemais,
}

#[derive(Debug, Error)]
pub enum ErroApp {
    /// Algo que o próprio usuário pode corrigir.
    #[error("{0}")]
    Validacao(String),

    #[error(transparent)]
    Numero(#[from] ErroNumero),

    #[error(transparent)]
    Preco(#[from] ErroPreco),

    #[error("Não foi possível localizar a pasta de dados do seu usuário neste computador.")]
    PastaDoUsuarioNaoEncontrada,

    #[error("Não foi possível acessar \"{}\". Verifique se a pasta existe, se você tem permissão e se o arquivo não está aberto em outro programa.", caminho.display())]
    Arquivo { caminho: PathBuf, source: std::io::Error },

    #[error("Não foi possível gravar o backup \"{}\". Verifique se há espaço e se a pasta aceita gravação.", caminho.display())]
    Backup { caminho: PathBuf, source: std::io::Error },

    #[error(
        "Não foi possível imprimir em \"{0}\". Veja se a impressora está ligada, conectada e com papel. A comanda pode ser impressa de novo em Vendas realizadas."
    )]
    Impressao(String),

    #[error("O arquivo de configuração \"{}\" tem um erro de escrita. Corrija-o ou apague-o para voltar ao padrão.\n\nDetalhe: {detalhe}", caminho.display())]
    ConfigInvalida { caminho: PathBuf, detalhe: String },

    #[error("O arquivo \"{}\" não é um banco de dados válido ou está danificado. Restaure um backup.", .0.display())]
    BancoInvalido(PathBuf),

    #[error(
        "Este banco de dados foi criado por uma versão mais nova do programa. Atualize o programa para abri-lo."
    )]
    BancoMaisNovo,

    #[error("O banco de dados está sendo usado por outro programa. Feche as outras janelas e tente de novo.")]
    BancoOcupado,

    #[error("Não foi possível ler ou gravar os dados. Nenhuma informação anterior foi alterada.")]
    Banco(#[source] rusqlite::Error),

    #[error("Não foi possível preparar o banco de dados para esta versão do programa.")]
    Migracao(#[source] rusqlite_migration::Error),
}

pub type Resultado<T> = Result<T, ErroApp>;

pub(crate) fn invalido<T>(mensagem: impl Into<String>) -> Resultado<T> {
    Err(ErroApp::Validacao(mensagem.into()))
}

impl From<rusqlite::Error> for ErroApp {
    fn from(erro: rusqlite::Error) -> Self {
        if banco_ocupado(&erro) { Self::BancoOcupado } else { Self::Banco(erro) }
    }
}

pub(crate) fn banco_ocupado(erro: &rusqlite::Error) -> bool {
    use rusqlite::ErrorCode::{DatabaseBusy, DatabaseLocked};
    matches!(erro.sqlite_error_code(), Some(DatabaseBusy | DatabaseLocked))
}
