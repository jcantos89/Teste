use chrono::NaiveDate;

use super::Id;
use super::dinheiro::Dinheiro;
use super::percentual::Percentual;

enum_codigo! {
    RegimeTributario {
        Mei => "mei", "MEI";
        SimplesNacional => "simples_nacional", "Simples Nacional";
        LucroPresumido => "lucro_presumido", "Lucro Presumido";
    }
}

enum_codigo! {
    CodigoTributo {
        Das => "DAS", "DAS (guia única)";
        Iss => "ISS", "ISS";
        Icms => "ICMS", "ICMS";
        Pis => "PIS", "PIS";
        Cofins => "COFINS", "COFINS";
        Cbs => "CBS", "CBS";
        Ibs => "IBS", "IBS";
        Irpj => "IRPJ", "IRPJ";
        Csll => "CSLL", "CSLL";
    }
}

/// Regra de um tributo durante um período.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TributoConfig {
    pub id: Id,
    pub regime: RegimeTributario,
    pub codigo: CodigoTributo,
    /// `None` enquanto o usuário não informar.
    pub aliquota: Option<Percentual>,
    /// Parte do faturamento sobre a qual o tributo incide.
    pub base_percentual: Percentual,
    /// Desconto sobre a alíquota (ex.: 40% na CBS de bares e restaurantes).
    pub reducao: Percentual,
    pub valor_fixo: Dinheiro,
    pub vigencia_inicio: NaiveDate,
    pub vigencia_fim: Option<NaiveDate>,
    pub confirmado: bool,
    pub ativo: bool,
}

impl TributoConfig {
    pub fn vigente_em(&self, data: NaiveDate) -> bool {
        self.ativo && data >= self.vigencia_inicio && self.vigencia_fim.is_none_or(|fim| data <= fim)
    }
}
