use super::Aplicacao;
use super::cadastros::exigir_nome;
use crate::domain::EnumCodigo;
use crate::domain::cnpj;
use crate::domain::configuracao::Tema;
use crate::domain::venda::RegraMeioAMeio;
use crate::erro::{Resultado, invalido};
use crate::infrastructure::repositorios::configuracao as repositorio;

const REGRA_MEIO_A_MEIO: &str = "regra_meio_a_meio";
const TEMA: &str = "tema";
const CNPJ: &str = "cnpj";
const NOME_ESTABELECIMENTO: &str = "nome_estabelecimento";

impl Aplicacao {
    pub fn tema(&self) -> Resultado<Tema> {
        let codigo = repositorio::ler(&self.conexao, TEMA)?;
        Ok(codigo.as_deref().and_then(Tema::de_codigo).unwrap_or(Tema::Claro))
    }

    pub fn salvar_tema(&self, tema: Tema) -> Resultado<()> {
        repositorio::gravar(&self.conexao, TEMA, tema.codigo())
    }

    pub fn regra_meio_a_meio(&self) -> Resultado<RegraMeioAMeio> {
        let codigo = repositorio::ler(&self.conexao, REGRA_MEIO_A_MEIO)?;
        Ok(codigo.as_deref().and_then(RegraMeioAMeio::de_codigo).unwrap_or(RegraMeioAMeio::MaiorPreco))
    }

    pub fn salvar_regra_meio_a_meio(&self, regra: RegraMeioAMeio) -> Resultado<()> {
        repositorio::gravar(&self.conexao, REGRA_MEIO_A_MEIO, regra.codigo())
    }

    pub fn nome_estabelecimento(&self) -> Resultado<String> {
        Ok(repositorio::ler(&self.conexao, NOME_ESTABELECIMENTO)?.unwrap_or_default())
    }

    /// Vazio enquanto não informado.
    pub fn cnpj(&self) -> Resultado<String> {
        Ok(repositorio::ler(&self.conexao, CNPJ)?.unwrap_or_default())
    }

    pub fn salvar_estabelecimento(&mut self, nome: &str, numero: &str) -> Resultado<()> {
        let nome = exigir_nome(nome)?;
        if !numero.trim().is_empty() && !cnpj::valido(numero) {
            return invalido("Este CNPJ não é válido. Confira os números.");
        }
        let tx = self.conexao.transaction()?;
        repositorio::gravar(&tx, NOME_ESTABELECIMENTO, &nome)?;
        repositorio::gravar(&tx, CNPJ, &cnpj::formatar(numero))?;
        tx.commit()?;
        Ok(())
    }
}
