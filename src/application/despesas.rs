use chrono::{Datelike, Days, NaiveDate};
use rusqlite::Connection;

use super::Aplicacao;
use crate::domain::data::{primeiro_dia_do_mes, proximo_vencimento, ultimo_dia_do_mes};
use crate::domain::despesa::{Despesa, DespesaRecorrente, Frequencia};
use crate::domain::dinheiro::Dinheiro;
use crate::domain::{Id, NOVO};
use crate::erro::{Resultado, invalido};
use crate::infrastructure::repositorios::{despesa as repositorio, log};

impl Aplicacao {
    /// Despesas que vencem no mês de `data`.
    pub fn despesas_do_mes(&self, data: NaiveDate) -> Resultado<Vec<Despesa>> {
        repositorio::listar(&self.conexao, primeiro_dia_do_mes(data), ultimo_dia_do_mes(data))
    }

    /// Grava a despesa. Com `repetir`, em uma nova, cria também a recorrência.
    pub fn salvar_despesa(&mut self, despesa: &Despesa, repetir: Option<Frequencia>) -> Resultado<()> {
        let despesa = Despesa { descricao: validar(&despesa.descricao, despesa.valor)?, ..despesa.clone() };
        let hoje = self.hoje();
        let tx = self.conexao.transaction()?;
        match repetir.filter(|_| despesa.id == NOVO) {
            None => {
                repositorio::salvar(&tx, &despesa)?;
            }
            Some(frequencia) => {
                // Uma data digitada errado (ano 2002) criaria centenas de lançamentos.
                if despesa.vencimento < hoje - Days::new(366) {
                    return invalido("Para repetir, o primeiro vencimento deve ser de até um ano atrás.");
                }
                let dia_mes = despesa.vencimento.day();
                let mut modelo = DespesaRecorrente {
                    id: NOVO,
                    categoria_id: despesa.categoria_id,
                    descricao: despesa.descricao.clone(),
                    valor: despesa.valor,
                    frequencia,
                    proximo_vencimento: proximo_vencimento(despesa.vencimento, frequencia, dia_mes),
                    dia_mes,
                    ativo: true,
                };
                modelo.id = repositorio::salvar_recorrente(&tx, &modelo)?;
                repositorio::salvar(&tx, &Despesa { recorrente_id: Some(modelo.id), ..despesa })?;
                lancar_ate(&tx, modelo, ultimo_dia_do_mes(hoje))?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn definir_pagamento_despesa(&mut self, id: Id, pago_em: Option<NaiveDate>) -> Resultado<()> {
        repositorio::definir_pagamento(&self.conexao, id, pago_em)
    }

    pub fn excluir_despesa(&mut self, despesa: &Despesa) -> Resultado<()> {
        let agora = self.agora();
        let tx = self.conexao.transaction()?;
        repositorio::excluir(&tx, despesa.id)?;
        let detalhe = format!("{}: {}", despesa.descricao, despesa.valor);
        log::registrar(&tx, agora, "excluir", "despesa", despesa.id, &detalhe)?;
        tx.commit()?;
        Ok(())
    }

    pub fn despesas_recorrentes(&self) -> Resultado<Vec<DespesaRecorrente>> {
        repositorio::listar_recorrentes(&self.conexao)
    }

    /// Vale para os próximos lançamentos; os já criados não mudam.
    /// Ao retomar uma recorrência pausada, o período parado não é cobrado.
    pub fn salvar_recorrente(&mut self, modelo: &DespesaRecorrente) -> Resultado<()> {
        let mut modelo =
            DespesaRecorrente { descricao: validar(&modelo.descricao, modelo.valor)?, ..modelo.clone() };
        let hoje = self.hoje();
        let tx = self.conexao.transaction()?;
        let estava_ativo = repositorio::listar_recorrentes(&tx)?
            .iter()
            .any(|anterior| anterior.id == modelo.id && anterior.ativo);
        if modelo.ativo && !estava_ativo {
            while modelo.proximo_vencimento < hoje {
                modelo.proximo_vencimento =
                    proximo_vencimento(modelo.proximo_vencimento, modelo.frequencia, modelo.dia_mes);
            }
        }
        repositorio::salvar_recorrente(&tx, &modelo)?;
        if modelo.ativo {
            lancar_ate(&tx, modelo, ultimo_dia_do_mes(hoje))?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn excluir_recorrente(&mut self, id: Id) -> Resultado<()> {
        repositorio::excluir_recorrente(&self.conexao, id)
    }

    /// Lança as despesas recorrentes que vencem até o fim do mês de `hoje`.
    pub fn lancar_recorrentes(&mut self, hoje: NaiveDate) -> Resultado<()> {
        let tx = self.conexao.transaction()?;
        for modelo in repositorio::listar_recorrentes(&tx)?.into_iter().filter(|m| m.ativo) {
            lancar_ate(&tx, modelo, ultimo_dia_do_mes(hoje))?;
        }
        tx.commit()?;
        Ok(())
    }
}

fn lancar_ate(conexao: &Connection, mut modelo: DespesaRecorrente, limite: NaiveDate) -> Resultado<()> {
    if modelo.proximo_vencimento > limite {
        return Ok(());
    }
    while modelo.proximo_vencimento <= limite {
        repositorio::salvar(
            conexao,
            &Despesa {
                id: NOVO,
                categoria_id: modelo.categoria_id,
                recorrente_id: Some(modelo.id),
                descricao: modelo.descricao.clone(),
                valor: modelo.valor,
                vencimento: modelo.proximo_vencimento,
                pago_em: None,
                observacoes: String::new(),
            },
        )?;
        modelo.proximo_vencimento =
            proximo_vencimento(modelo.proximo_vencimento, modelo.frequencia, modelo.dia_mes);
    }
    repositorio::salvar_recorrente(conexao, &modelo)?;
    Ok(())
}

fn validar(descricao: &str, valor: Dinheiro) -> Resultado<String> {
    let descricao = descricao.trim();
    if descricao.is_empty() {
        return invalido("Informe a descrição.");
    }
    if valor <= Dinheiro::ZERO {
        return invalido("Informe um valor maior que zero.");
    }
    Ok(descricao.to_owned())
}
