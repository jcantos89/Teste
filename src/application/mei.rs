use chrono::{Datelike, NaiveDate};

use super::Aplicacao;
use crate::domain::EnumCodigo;
use crate::domain::data::primeiro_dia_do_mes;
use crate::domain::dinheiro::Dinheiro;
use crate::domain::imposto::{CodigoTributo, RegimeTributario, TributoConfig};
use crate::domain::mei::{AtividadeMei, GuiaMei, LimiteMei, salario_minimo};
use crate::erro::{Resultado, invalido};
use crate::infrastructure::repositorios::configuracao;

const ATIVIDADE: &str = "mei_atividade";
const ABERTURA: &str = "mei_abertura";

/// O que o usuário informa sobre um ano.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnoMei {
    pub ano: i32,
    pub salario_minimo: Dinheiro,
    /// Falso quando o valor é só uma suposição desta versão do programa.
    pub salario_oficial: bool,
    /// Vendido no ano sem passar pelo programa; conta para o limite.
    pub vendido_fora: Dinheiro,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DadosMei {
    pub atividade: AtividadeMei,
    pub abertura: Option<NaiveDate>,
    pub anos: Vec<AnoMei>,
}

fn chave_salario(ano: i32) -> String {
    format!("mei_salario_minimo_{ano}")
}

fn chave_fora(ano: i32) -> String {
    format!("mei_vendido_fora_{ano}")
}

impl Aplicacao {
    fn valor_do_ano(&self, chave: &str) -> Resultado<Option<Dinheiro>> {
        let texto = configuracao::ler(&self.conexao, chave)?;
        Ok(texto.and_then(|v| v.parse().ok()).map(Dinheiro::de_centavos))
    }

    pub fn ano_mei(&self, ano: i32) -> Resultado<AnoMei> {
        let informado = self.valor_do_ano(&chave_salario(ano))?;
        let (padrao, oficial) = salario_minimo(ano);
        Ok(AnoMei {
            ano,
            salario_minimo: informado.unwrap_or(padrao),
            salario_oficial: oficial || informado.is_some(),
            vendido_fora: self.valor_do_ano(&chave_fora(ano))?.unwrap_or_default(),
        })
    }

    /// Dados deste ano e do próximo.
    pub fn dados_mei(&self) -> Resultado<DadosMei> {
        let ano = self.hoje().year();
        Ok(DadosMei {
            atividade: configuracao::ler(&self.conexao, ATIVIDADE)?
                .as_deref()
                .and_then(AtividadeMei::de_codigo)
                .unwrap_or(AtividadeMei::Comercio),
            abertura: configuracao::ler(&self.conexao, ABERTURA)?.and_then(|d| d.parse().ok()),
            anos: vec![self.ano_mei(ano)?, self.ano_mei(ano + 1)?],
        })
    }

    pub fn salvar_dados_mei(&mut self, dados: &DadosMei) -> Resultado<()> {
        if dados.anos.iter().any(|a| a.salario_minimo <= Dinheiro::ZERO || a.vendido_fora < Dinheiro::ZERO) {
            return invalido("Confira os valores: o salário mínimo deve ser maior que zero.");
        }
        if dados.abertura.is_some_and(|d| d > self.hoje()) {
            return invalido("A abertura do CNPJ não pode ser no futuro.");
        }
        let tx = self.conexao.transaction()?;
        configuracao::gravar(&tx, ATIVIDADE, dados.atividade.codigo())?;
        configuracao::gravar(&tx, ABERTURA, &dados.abertura.map(|d| d.to_string()).unwrap_or_default())?;
        for a in &dados.anos {
            // Vazio enquanto valer o do programa, para uma versão nova poder corrigi-lo.
            let salario = if a.salario_oficial || a.salario_minimo != salario_minimo(a.ano).0 {
                a.salario_minimo.centavos().to_string()
            } else {
                String::new()
            };
            configuracao::gravar(&tx, &chave_salario(a.ano), &salario)?;
            configuracao::gravar(&tx, &chave_fora(a.ano), &a.vendido_fora.centavos().to_string())?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Quanto do limite deste ano já foi usado, contando o que foi vendido fora do programa.
    pub fn limite_mei(&self) -> Resultado<LimiteMei> {
        let hoje = self.hoje();
        let inicio = NaiveDate::from_ymd_opt(hoje.year(), 1, 1).unwrap_or(hoje);
        let faturado = self.desempenho(inicio, hoje)?.faturamento() + self.ano_mei(hoje.year())?.vendido_fora;
        Ok(LimiteMei::calcular(hoje, faturado, self.dados_mei()?.abertura))
    }

    /// Preenche a guia do MEI pela lei, a não ser que o usuário tenha fixado um valor.
    /// Antes da abertura do CNPJ não há guia.
    pub(super) fn calcular_guia_mei(
        &self,
        tributos: Vec<TributoConfig>,
        mes: NaiveDate,
    ) -> Resultado<Vec<TributoConfig>> {
        let dados = self.dados_mei()?;
        if dados.abertura.is_some_and(|a| primeiro_dia_do_mes(a) > mes) {
            return Ok(Vec::new());
        }
        tributos
            .into_iter()
            .map(|t| {
                let automatica =
                    t.regime == RegimeTributario::Mei && t.codigo == CodigoTributo::Das && t.a_informar();
                if !automatica {
                    return Ok(t);
                }
                let ano = self.ano_mei(mes.year())?;
                let guia = GuiaMei::calcular(ano.ano, dados.atividade, ano.salario_minimo)?;
                Ok(TributoConfig { valor_fixo: guia.total(), ..t })
            })
            .collect()
    }
}
