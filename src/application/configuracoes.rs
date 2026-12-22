use super::Aplicacao;
use crate::domain::EnumCodigo;
use crate::domain::configuracao::Tema;
use crate::erro::Resultado;
use crate::infrastructure::repositorios::configuracao as repositorio;

const TEMA: &str = "tema";
const NOME_ESTABELECIMENTO: &str = "nome_estabelecimento";

impl Aplicacao {
    pub fn tema(&self) -> Resultado<Tema> {
        let codigo = repositorio::ler(&self.conexao, TEMA)?;
        Ok(codigo.as_deref().and_then(Tema::de_codigo).unwrap_or(Tema::Claro))
    }

    pub fn salvar_tema(&self, tema: Tema) -> Resultado<()> {
        repositorio::gravar(&self.conexao, TEMA, tema.codigo())
    }

    pub fn nome_estabelecimento(&self) -> Resultado<String> {
        Ok(repositorio::ler(&self.conexao, NOME_ESTABELECIMENTO)?.unwrap_or_default())
    }
}
