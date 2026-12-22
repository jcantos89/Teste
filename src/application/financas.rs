use chrono::NaiveDate;

use super::Aplicacao;
use super::cadastros::exigir_nome;
use crate::domain::Id;
use crate::domain::data::{primeiro_dia_do_mes, ultimo_dia_do_mes};
use crate::domain::dinheiro::Dinheiro;
use crate::domain::financeiro::{Desempenho, Lancamento};
use crate::domain::receita::ReceitaManual;
use crate::erro::{Resultado, invalido};
use crate::infrastructure::repositorios::{fluxo, log, receita};

impl Aplicacao {
    /// O que entrou e saiu do caixa, incluindo as duas datas.
    pub fn caixa(&self, de: NaiveDate, ate: NaiveDate) -> Resultado<Vec<Lancamento>> {
        fluxo::lancamentos(&self.conexao, de, ate)
    }

    pub fn desempenho(&self, de: NaiveDate, ate: NaiveDate) -> Resultado<Desempenho> {
        fluxo::desempenho(&self.conexao, de, ate)
    }

    pub fn receitas_do_mes(&self, mes: NaiveDate) -> Resultado<Vec<ReceitaManual>> {
        receita::listar(&self.conexao, primeiro_dia_do_mes(mes), ultimo_dia_do_mes(mes))
    }

    pub fn salvar_receita(&mut self, r: &ReceitaManual) -> Resultado<Id> {
        let r = ReceitaManual { descricao: exigir_nome(&r.descricao)?, ..r.clone() };
        if r.valor <= Dinheiro::ZERO {
            return invalido("Informe um valor maior que zero.");
        }
        if r.data > self.hoje() {
            return invalido("Lance a receita só quando o dinheiro entrar; a data não pode ser no futuro.");
        }
        receita::salvar(&self.conexao, &r)
    }

    pub fn excluir_receita(&mut self, r: &ReceitaManual) -> Resultado<()> {
        let agora = self.agora();
        let tx = self.conexao.transaction()?;
        receita::excluir(&tx, r.id)?;
        log::registrar(
            &tx,
            agora,
            "excluir",
            "receita_manual",
            r.id,
            &format!("{}: {}", r.descricao, r.valor),
        )?;
        tx.commit()?;
        Ok(())
    }
}
