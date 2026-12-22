//! Guia mensal (DAS-MEI) e limite de faturamento do microempreendedor individual.
//!
//! Fontes: LC 123/2006 (arts. 18-A a 18-C e Anexo VII, incluído pela LC 214/2025) e
//! LC 238/2026, que aumentou o limite a partir de 2027.

use chrono::{Datelike, NaiveDate};

use super::dinheiro::Dinheiro;
use super::percentual::Percentual;
use crate::erro::ErroNumero;

enum_codigo! {
    /// Define se a guia leva ICMS, ISS ou os dois.
    AtividadeMei {
        Comercio => "comercio", "Comércio ou indústria";
        Servicos => "servicos", "Serviços";
        Ambos => "ambos", "Comércio e serviços";
    }
}

const fn reais(centavos: i64) -> Dinheiro {
    Dinheiro::de_centavos(centavos)
}

/// O que a lei fixa para um ano.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegrasDoAno {
    pub limite: Dinheiro,
    /// Usado no ano de abertura: vale por mês de atividade.
    pub limite_mensal: Dinheiro,
    pub empregados: u8,
    icms: Dinheiro,
    iss: Dinheiro,
    /// CBS e IBS somados. Em 2027 e 2028 são R$ 0,994 e R$ 0,006.
    cbs_ibs: Dinheiro,
}

impl RegrasDoAno {
    pub fn de(ano: i32) -> Self {
        let (limite, limite_mensal, empregados) = match ano {
            ..=2026 => (8_100_000, 675_000, 1),
            2027 => (11_000_000, 916_667, 2),
            2028.. => (14_000_000, 1_166_667, 2),
        };
        // De 2029 a 2032, ICMS e ISS caem 10% ao ano e o IBS sobe; em 2033 os dois acabam.
        let (icms, iss, cbs_ibs) = match ano {
            ..=2026 => (100, 500, 0),
            2027 | 2028 => (100, 500, 100),
            2029 => (90, 450, 120),
            2030 => (80, 400, 140),
            2031 => (70, 350, 160),
            2032 => (60, 300, 180),
            2033.. => (0, 0, 300),
        };
        Self {
            limite: reais(limite),
            limite_mensal: reais(limite_mensal),
            empregados,
            icms: reais(icms),
            iss: reais(iss),
            cbs_ibs: reais(cbs_ibs),
        }
    }
}

/// Salário mínimo conhecido quando esta versão foi feita. Para os anos seguintes
/// devolve o último e `false`: o usuário precisa informar o novo.
pub fn salario_minimo(ano: i32) -> (Dinheiro, bool) {
    match ano {
        ..=2024 => (reais(141_200), ano == 2024),
        2025 => (reais(151_800), true),
        2026 => (reais(162_100), true),
        // Anunciado pelo governo em dezembro de 2026; o decreto ainda não havia saído.
        2027 => (reais(174_300), false),
        2028.. => (reais(174_300), false),
    }
}

/// INSS do MEI: 5% do salário mínimo.
const INSS: Percentual = Percentual::de_centesimos(500);

/// O que compõe a guia de um mês.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuiaMei {
    pub inss: Dinheiro,
    pub icms: Dinheiro,
    pub iss: Dinheiro,
    pub cbs_ibs: Dinheiro,
}

impl GuiaMei {
    pub fn calcular(ano: i32, atividade: AtividadeMei, salario: Dinheiro) -> Result<Self, ErroNumero> {
        let r = RegrasDoAno::de(ano);
        let se = |paga: bool, valor| if paga { valor } else { Dinheiro::ZERO };
        Ok(Self {
            inss: INSS.aplicar(salario)?,
            icms: se(atividade != AtividadeMei::Servicos, r.icms),
            iss: se(atividade != AtividadeMei::Comercio, r.iss),
            cbs_ibs: r.cbs_ibs,
        })
    }

    pub fn total(&self) -> Dinheiro {
        self.inss + self.icms + self.iss + self.cbs_ibs
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SituacaoLimite {
    Tranquilo,
    /// Passou de 80% do limite.
    Perto,
    /// Dentro do limite, mas o ritmo do ano leva a passar dele.
    RitmoAlto,
    /// Passou em até 20%: deixa de ser MEI em janeiro.
    Passou,
    /// Passou de 20%: deixa de ser MEI desde o começo do ano.
    PassouMuito,
}

/// Quanto do limite anual já foi usado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LimiteMei {
    pub ano: i32,
    pub limite: Dinheiro,
    pub faturado: Dinheiro,
    /// Faturamento do ano inteiro se o ritmo continuar; `None` com menos de 30 dias.
    pub projecao: Option<Dinheiro>,
}

impl LimiteMei {
    /// `abertura` só interessa se foi no mesmo ano: o limite fica proporcional aos meses.
    pub fn calcular(hoje: NaiveDate, faturado: Dinheiro, abertura: Option<NaiveDate>) -> Self {
        let regras = RegrasDoAno::de(hoje.year());
        let abertura = abertura.filter(|a| a.year() == hoje.year() && *a <= hoje);
        let limite = match abertura {
            Some(a) if a.month() > 1 => {
                reais(regras.limite_mensal.centavos() * i64::from(13 - a.month())).min(regras.limite)
            }
            _ => regras.limite,
        };
        let primeiro = |ano| NaiveDate::from_ymd_opt(ano, 1, 1).unwrap_or(hoje);
        let inicio = abertura.unwrap_or_else(|| primeiro(hoje.year()));
        let corridos = (hoje - inicio).num_days() + 1;
        let todos = (primeiro(hoje.year() + 1) - inicio).num_days();
        let projecao = (corridos >= 30)
            .then(|| i128::from(faturado.centavos()) * i128::from(todos) / i128::from(corridos))
            .and_then(|v| i64::try_from(v).ok())
            .map(reais);
        Self { ano: hoje.year(), limite, faturado, projecao }
    }

    /// 120% do limite: daí em diante a perda do MEI é retroativa.
    pub fn tolerancia(&self) -> Dinheiro {
        reais(self.limite.centavos() + self.limite.centavos() / 5)
    }

    pub fn usado(&self) -> Percentual {
        Percentual::razao(self.faturado, self.limite).unwrap_or_default()
    }

    pub fn situacao(&self) -> SituacaoLimite {
        if self.faturado > self.tolerancia() {
            SituacaoLimite::PassouMuito
        } else if self.faturado > self.limite {
            SituacaoLimite::Passou
        } else if self.usado() >= Percentual::de_centesimos(8000) {
            SituacaoLimite::Perto
        } else if self.projecao.is_some_and(|p| p > self.limite) {
            SituacaoLimite::RitmoAlto
        } else {
            SituacaoLimite::Tranquilo
        }
    }

    /// Explica a situação e o que fazer; `None` quando está tudo bem.
    pub fn aviso(&self) -> Option<String> {
        let Self { ano, limite, .. } = self;
        match self.situacao() {
            SituacaoLimite::Tranquilo => None,
            SituacaoLimite::Perto => {
                Some(format!("Você já usou {} do limite do MEI de {ano}, que é {limite}.", self.usado()))
            }
            SituacaoLimite::RitmoAlto => Some(format!(
                "No ritmo atual, o faturamento de {ano} chega a {} e passa do limite do MEI, que é {limite}.",
                self.projecao.unwrap_or_default()
            )),
            SituacaoLimite::Passou => Some(format!(
                "O faturamento passou do limite do MEI de {ano} em até 20%. Você paga uma guia sobre o excesso e vira microempresa em janeiro. Fale com seu contador."
            )),
            SituacaoLimite::PassouMuito => Some(format!(
                "O faturamento passou do limite do MEI de {ano} em mais de 20%. Os impostos de microempresa são cobrados desde o começo do ano. Fale com seu contador agora."
            )),
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn guia(ano: i32, atividade: AtividadeMei) -> i64 {
        GuiaMei::calcular(ano, atividade, salario_minimo(ano).0).unwrap().total().centavos()
    }

    #[test]
    fn guia_por_ano_e_atividade() {
        use AtividadeMei::{Ambos, Comercio, Servicos};
        assert_eq!([Comercio, Servicos, Ambos].map(|a| guia(2026, a)), [8205, 8605, 8705]);
        // 5% de R$ 1.743 = R$ 87,15, mais R$ 1,00 de CBS e IBS.
        assert_eq!([Comercio, Servicos, Ambos].map(|a| guia(2027, a)), [8915, 9315, 9415]);
        // Totais do Anexo VII, sem o INSS.
        let sem_inss = |ano| guia(ano, Ambos) - 8715;
        assert_eq!([2028, 2029, 2030, 2031, 2032, 2033].map(sem_inss), [700, 660, 620, 580, 540, 300]);
        assert_eq!(guia(2040, Comercio), guia(2033, Servicos));
    }

    fn situacao(data: &str, faturado: i64, abertura: Option<&str>) -> (i64, SituacaoLimite) {
        let l = LimiteMei::calcular(
            data.parse().unwrap(),
            reais(faturado * 100),
            abertura.map(|a| a.parse().unwrap()),
        );
        assert_eq!(l.aviso().is_none(), l.situacao() == SituacaoLimite::Tranquilo);
        (l.limite.centavos() / 100, l.situacao())
    }

    #[test]
    fn limite_por_ano_e_excesso() {
        use SituacaoLimite::*;
        assert_eq!(situacao("2026-12-31", 80_000, None), (81_000, Perto));
        assert_eq!(situacao("2027-12-31", 80_000, None), (110_000, Tranquilo));
        assert_eq!(situacao("2027-06-30", 60_000, None), (110_000, RitmoAlto));
        assert_eq!(situacao("2027-01-10", 20_000, None), (110_000, Tranquilo));
        assert_eq!(situacao("2027-12-31", 110_000, None).1, Perto);
        assert_eq!(situacao("2027-12-31", 132_000, None).1, Passou);
        assert_eq!(situacao("2027-12-31", 132_001, None).1, PassouMuito);
        assert_eq!(situacao("2028-12-31", 100_000, None), (140_000, Tranquilo));
    }

    #[test]
    fn no_ano_de_abertura_o_limite_e_proporcional() {
        // Exemplo do Sebrae: aberto em julho de 2027, R$ 55 mil.
        assert_eq!(situacao("2027-12-31", 30_000, Some("2027-07-10")).0, 55_000);
        assert_eq!(situacao("2028-12-31", 30_000, Some("2027-07-10")).0, 140_000);
        assert_eq!(situacao("2027-12-31", 30_000, Some("2027-01-05")).0, 110_000);
    }
}
