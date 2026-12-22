use super::Aplicacao;
use crate::domain::fidelidade::RegraFidelidade;
use crate::erro::{Resultado, invalido};
use crate::infrastructure::repositorios::configuracao;

const PEDIDOS: &str = "fidelidade_pedidos";
const DIAS: &str = "fidelidade_dias";
const BRINDE: &str = "fidelidade_brinde";

impl Aplicacao {
    pub fn regra_de_fidelidade(&self) -> Resultado<RegraFidelidade> {
        let padrao = RegraFidelidade::default();
        let numero = |chave, padrao| -> Resultado<u32> {
            Ok(configuracao::ler(&self.conexao, chave)?.and_then(|v| v.parse().ok()).unwrap_or(padrao))
        };
        Ok(RegraFidelidade {
            pedidos: numero(PEDIDOS, padrao.pedidos)?,
            dias: numero(DIAS, padrao.dias)?,
            brinde: configuracao::ler(&self.conexao, BRINDE)?.unwrap_or(padrao.brinde),
        })
    }

    pub fn salvar_regra_de_fidelidade(&mut self, regra: &RegraFidelidade) -> Resultado<()> {
        if !(1..=1000).contains(&regra.pedidos) || !(1..=3650).contains(&regra.dias) {
            return invalido("Informe de 1 a 1.000 pedidos e de 1 a 3.650 dias.");
        }
        let tx = self.conexao.transaction()?;
        configuracao::gravar(&tx, PEDIDOS, &regra.pedidos.to_string())?;
        configuracao::gravar(&tx, DIAS, &regra.dias.to_string())?;
        configuracao::gravar(&tx, BRINDE, regra.brinde.trim())?;
        tx.commit()?;
        Ok(())
    }
}
