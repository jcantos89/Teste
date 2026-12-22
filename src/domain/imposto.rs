use chrono::NaiveDate;

use super::Id;
use super::dinheiro::Dinheiro;
use super::percentual::Percentual;
use crate::erro::ErroNumero;

enum_codigo! {
    RegimeTributario {
        // Um só % sobre o faturamento, informado pelo usuário.
        PercentualUnico => "percentual_unico", "Percentual único";
        Mei => "mei", "MEI";
        SimplesNacional => "simples_nacional", "Simples Nacional";
        LucroPresumido => "lucro_presumido", "Lucro Presumido";
    }
}

enum_codigo! {
    CodigoTributo {
        Unico => "UNICO", "Impostos";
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

impl TributoConfig {
    /// "CBS (9,00% com redução de 40,00%)".
    pub fn descricao(&self) -> String {
        let mut partes = Vec::new();
        if let Some(aliquota) = self.aliquota {
            partes.push(aliquota.to_string());
        }
        if self.base_percentual != Percentual::CEM {
            partes.push(format!("sobre {} do faturamento", self.base_percentual));
        }
        if self.reducao != Percentual::ZERO {
            partes.push(format!("com redução de {}", self.reducao));
        }
        if self.valor_fixo != Dinheiro::ZERO {
            partes.push(format!("{} por mês", self.valor_fixo));
        }
        if partes.is_empty() {
            return self.codigo.rotulo().to_owned();
        }
        format!("{} ({})", self.codigo.rotulo(), partes.join(" "))
    }

    /// Falta o usuário dizer quanto paga.
    pub fn a_informar(&self) -> bool {
        self.aliquota.is_none() && self.valor_fixo == Dinheiro::ZERO
    }

    /// Parte do faturamento que vira imposto, em trilionésimos.
    fn carga(&self) -> i128 {
        i128::from(self.aliquota.unwrap_or_default().centesimos())
            * i128::from(self.base_percentual.centesimos())
            * i128::from(Percentual::CEM.centesimos() - self.reducao.centesimos())
    }

    fn valor(&self, faturamento: Dinheiro) -> Result<Dinheiro, ErroNumero> {
        let produto = i128::from(faturamento.centavos()) * self.carga();
        let centavos = i64::try_from((produto + CARGA_TOTAL / 2) / CARGA_TOTAL);
        Ok(Dinheiro::de_centavos(centavos.map_err(|_| ErroNumero::GrandeDemais)?) + self.valor_fixo)
    }
}

/// 100% × 100% × 100%, cada um em centésimos de %.
const CARGA_TOTAL: i128 = 1_000_000_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinhaImposto {
    pub tributo: TributoConfig,
    /// Parte do faturamento sobre a qual incide.
    pub base: Dinheiro,
    /// `None` quando a alíquota ainda não foi informada.
    pub valor: Option<Dinheiro>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EstimativaImpostos {
    pub faturamento: Dinheiro,
    pub linhas: Vec<LinhaImposto>,
    pub total: Dinheiro,
}

impl EstimativaImpostos {
    /// `tributos` já deve conter só os do regime e do mês em questão.
    pub fn calcular(tributos: &[TributoConfig], faturamento: Dinheiro) -> Result<Self, ErroNumero> {
        let faturamento = faturamento.max(Dinheiro::ZERO);
        let linhas = tributos
            .iter()
            .map(|t| {
                Ok(LinhaImposto {
                    base: t.base_percentual.aplicar(faturamento)?,
                    valor: if t.a_informar() { None } else { Some(t.valor(faturamento)?) },
                    tributo: t.clone(),
                })
            })
            .collect::<Result<Vec<_>, ErroNumero>>()?;
        let total = linhas.iter().filter_map(|l| l.valor).sum();
        Ok(Self { faturamento, linhas, total })
    }

    pub fn incompleta(&self) -> bool {
        self.linhas.iter().any(|l| l.valor.is_none())
    }

    pub fn a_confirmar(&self) -> bool {
        self.linhas.iter().any(|l| !l.tributo.confirmado)
    }
}

/// Faturamento em que os impostos chegam a `alvo`.
/// `None` quando eles não dependem do faturamento.
pub fn faturamento_para_imposto(tributos: &[TributoConfig], alvo: Dinheiro) -> Option<Dinheiro> {
    let carga: i128 = tributos.iter().map(TributoConfig::carga).sum();
    let fixo: Dinheiro = tributos.iter().map(|t| t.valor_fixo).sum();
    if carga <= 0 {
        return None;
    }
    dividir_para_cima(alvo - fixo, carga, CARGA_TOTAL)
}

/// Quanto vender para que a sobra depois dos ingredientes pague `valor`.
pub fn vendas_para_pagar(valor: Dinheiro, margem_bruta: Percentual) -> Option<Dinheiro> {
    if margem_bruta <= Percentual::ZERO {
        return None;
    }
    dividir_para_cima(valor, margem_bruta.centesimos().into(), Percentual::CEM.centesimos().into())
}

fn dividir_para_cima(valor: Dinheiro, parte: i128, todo: i128) -> Option<Dinheiro> {
    let produto = i128::from(valor.max(Dinheiro::ZERO).centavos()) * todo;
    i64::try_from((produto + parte - 1) / parte).ok().map(Dinheiro::de_centavos)
}

/// Faixas do Anexo I (comércio): receita até, alíquota nominal e parcela a deduzir.
const ANEXO_I: [(i64, i64, i64); 6] = [
    (18_000_000, 400, 0),
    (36_000_000, 730, 594_000),
    (72_000_000, 950, 1_386_000),
    (180_000_000, 1070, 2_250_000),
    (360_000_000, 1430, 8_730_000),
    (480_000_000, 1900, 37_800_000),
];

/// Alíquota efetiva do Simples pela receita dos últimos 12 meses.
/// `None` se não houve receita ou se ela passa do limite do regime.
pub fn aliquota_do_simples(receita_12_meses: Dinheiro) -> Option<Percentual> {
    let receita = receita_12_meses.centavos();
    if receita <= 0 {
        return None;
    }
    let &(_, nominal, deduzir) = ANEXO_I.iter().find(|(ate, ..)| receita <= *ate)?;
    let devido = Percentual::de_centesimos(nominal).aplicar(receita_12_meses).ok()?;
    Percentual::razao(devido - Dinheiro::de_centavos(deduzir), receita_12_meses)
}

#[cfg(test)]
mod testes {
    use super::*;

    fn tributo(
        codigo: CodigoTributo,
        aliquota: Option<i64>,
        base: i64,
        reducao: i64,
        fixo: i64,
    ) -> TributoConfig {
        TributoConfig {
            id: 1,
            regime: RegimeTributario::LucroPresumido,
            codigo,
            aliquota: aliquota.map(Percentual::de_centesimos),
            base_percentual: Percentual::de_centesimos(base),
            reducao: Percentual::de_centesimos(reducao),
            valor_fixo: Dinheiro::de_centavos(fixo),
            vigencia_inicio: NaiveDate::default(),
            vigencia_fim: None,
            confirmado: false,
            ativo: true,
        }
    }

    const fn reais(valor: i64) -> Dinheiro {
        Dinheiro::de_centavos(valor * 100)
    }

    #[test]
    fn cbs_usa_base_e_reducao() {
        let tributos = [
            tributo(CodigoTributo::Cbs, Some(900), 10_000, 4000, 0), // 9% com 40% de redução = 5,4%
            tributo(CodigoTributo::Irpj, Some(1500), 800, 0, 0),     // 15% sobre 8% = 1,2%
            tributo(CodigoTributo::Iss, None, 10_000, 0, 0),
        ];
        let e = EstimativaImpostos::calcular(&tributos, reais(50_000)).unwrap();
        let valores: Vec<_> = e.linhas.iter().map(|l| l.valor).collect();
        assert_eq!(valores, [Some(reais(2700)), Some(reais(600)), None]);
        assert_eq!((e.total, e.linhas[1].base), (reais(3300), reais(4000)));
        assert!(e.incompleta() && e.a_confirmar());
    }

    #[test]
    fn mei_paga_valor_fixo_mesmo_sem_vender() {
        let das = [tributo(CodigoTributo::Das, None, 10_000, 0, 8_190)];
        let e = EstimativaImpostos::calcular(&das, Dinheiro::ZERO).unwrap();
        assert_eq!((e.total.centavos(), e.incompleta()), (8_190, false));
        assert_eq!(faturamento_para_imposto(&das, reais(100)), None);
    }

    #[test]
    fn simulador_e_o_inverso_do_calculo() {
        let tributos = [
            tributo(CodigoTributo::Pis, Some(65), 10_000, 0, 0),
            tributo(CodigoTributo::Cofins, Some(300), 10_000, 0, 1_000),
        ];
        for alvo in [1_001, 36_500, 123_457] {
            let alvo = Dinheiro::de_centavos(alvo);
            let faturamento = faturamento_para_imposto(&tributos, alvo).unwrap();
            let total = EstimativaImpostos::calcular(&tributos, faturamento).unwrap().total;
            assert!((total - alvo).centavos().abs() <= 1, "{alvo}: {total}");
        }
        assert_eq!(faturamento_para_imposto(&tributos, Dinheiro::ZERO), Some(Dinheiro::ZERO));
        // Com 60% de sobra, R$ 600 de guia pedem R$ 1.000 em vendas.
        assert_eq!(vendas_para_pagar(reais(600), Percentual::de_centesimos(6000)), Some(reais(1000)));
        assert_eq!(vendas_para_pagar(reais(600), Percentual::ZERO), None);
    }

    #[test]
    fn simples_calcula_aliquota_efetiva() {
        let efetiva = |valor| aliquota_do_simples(reais(valor)).map(Percentual::centesimos);
        assert_eq!(efetiva(100_000), Some(400));
        assert_eq!(efetiva(300_000), Some(532)); // (300.000 × 7,3% − 5.940) / 300.000
        assert_eq!(efetiva(180_000), Some(400));
        assert_eq!((efetiva(0), efetiva(4_800_001)), (None, None));
    }
}
