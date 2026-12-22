use chrono::NaiveDate;

use super::Aplicacao;
use crate::domain::data::{primeiro_dia_do_mes, somar_meses, ultimo_dia_do_mes};
use crate::domain::dinheiro::Dinheiro;
use crate::domain::imposto::{EstimativaImpostos, RegimeTributario, TributoConfig};
use crate::domain::percentual::Percentual;
use crate::domain::{EnumCodigo, NOVO};
use crate::erro::{Resultado, invalido};
use crate::infrastructure::repositorios::{configuracao, tributo as repositorio};

const REGIME: &str = "regime_tributario";

impl Aplicacao {
    pub fn regime(&self) -> Resultado<RegimeTributario> {
        let codigo = configuracao::ler(&self.conexao, REGIME)?;
        Ok(codigo
            .as_deref()
            .and_then(RegimeTributario::de_codigo)
            .unwrap_or(RegimeTributario::PercentualUnico))
    }

    pub fn salvar_regime(&self, regime: RegimeTributario) -> Resultado<()> {
        configuracao::gravar(&self.conexao, REGIME, regime.codigo())
    }

    /// Tributos do regime atual, com todas as vigências.
    pub fn tributos(&self) -> Resultado<Vec<TributoConfig>> {
        repositorio::listar(&self.conexao, self.regime()?)
    }

    /// Tributos do regime atual que valem no mês de `data`.
    pub fn tributos_do_mes(&self, data: NaiveDate) -> Resultado<Vec<TributoConfig>> {
        let mes = primeiro_dia_do_mes(data);
        let vigentes = self.tributos()?.into_iter().filter(|t| t.vigente_em(mes)).collect();
        if self.regime()? == RegimeTributario::Mei {
            return self.calcular_guia_mei(vigentes, mes);
        }
        Ok(vigentes)
    }

    pub fn impostos_do_mes(&self, data: NaiveDate) -> Resultado<EstimativaImpostos> {
        let faturamento = self.desempenho(primeiro_dia_do_mes(data), ultimo_dia_do_mes(data))?.faturamento();
        Ok(EstimativaImpostos::calcular(&self.tributos_do_mes(data)?, faturamento)?)
    }

    /// Troca o % do modo de percentual único. Com `so_daqui_em_diante`, os meses
    /// anteriores ao atual continuam com o antigo.
    pub fn salvar_percentual_unico(&mut self, novo: Percentual, so_daqui_em_diante: bool) -> Resultado<()> {
        let mes = primeiro_dia_do_mes(self.hoje());
        let atual = repositorio::listar(&self.conexao, RegimeTributario::PercentualUnico)?
            .into_iter()
            .find(|t| t.vigente_em(mes));
        let Some(atual) = atual else { return invalido("Não há um percentual em vigor neste mês.") };
        self.salvar_tributo(&TributoConfig {
            aliquota: Some(novo),
            vigencia_inicio: if so_daqui_em_diante { mes } else { atual.vigencia_inicio },
            confirmado: true,
            ..atual
        })
    }

    /// Faturamento dos 12 meses anteriores ao mês de `data`, base da faixa do Simples.
    pub fn faturamento_12_meses(&self, data: NaiveDate) -> Resultado<Dinheiro> {
        let mes = primeiro_dia_do_mes(data);
        let fim = mes.pred_opt().unwrap_or(mes);
        Ok(self.desempenho(somar_meses(mes, -12, 1), fim)?.faturamento())
    }

    /// Com a mesma data de início, corrige a regra. Com uma data posterior, a
    /// regra atual vale até a véspera e a nova começa ali; o passado não muda.
    pub fn salvar_tributo(&mut self, novo: &TributoConfig) -> Resultado<()> {
        let valido = |p: Percentual| (Percentual::ZERO..=Percentual::CEM).contains(&p);
        if !novo.aliquota.is_none_or(valido) || !valido(novo.base_percentual) || !valido(novo.reducao) {
            return invalido("Os percentuais devem ficar entre 0% e 100%.");
        }
        if novo.valor_fixo < Dinheiro::ZERO {
            return invalido("O valor fixo não pode ser negativo.");
        }
        let inicio = primeiro_dia_do_mes(novo.vigencia_inicio);
        let tx = self.conexao.transaction()?;
        let atual = repositorio::listar(&tx, novo.regime)?.into_iter().find(|t| t.id == novo.id);
        let Some(atual) = atual else { return invalido("Este tributo não existe mais.") };
        if inicio == atual.vigencia_inicio {
            repositorio::salvar(&tx, &TributoConfig { vigencia_fim: atual.vigencia_fim, ..novo.clone() })?;
        } else {
            if inicio < atual.vigencia_inicio || atual.vigencia_fim.is_some_and(|fim| inicio > fim) {
                return invalido("A nova alíquota deve começar dentro do período em que esta vale.");
            }
            repositorio::salvar(
                &tx,
                &TributoConfig {
                    id: NOVO,
                    vigencia_inicio: inicio,
                    vigencia_fim: atual.vigencia_fim,
                    ..novo.clone()
                },
            )?;
            repositorio::salvar(&tx, &TributoConfig { vigencia_fim: inicio.pred_opt(), ..atual })?;
        }
        tx.commit()?;
        Ok(())
    }
}
