use chrono::NaiveDate;

use super::Id;
use super::dinheiro::Dinheiro;
use super::percentual::Percentual;
use crate::erro::ErroNumero;

enum_codigo! {
    Vinculo {
        Clt => "clt", "CLT";
        Diarista => "diarista", "Diarista";
        Freelancer => "freelancer", "Freelancer";
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Funcionario {
    pub id: Id,
    pub nome: String,
    pub funcao: String,
    pub salario_base: Dinheiro,
    pub data_admissao: Option<NaiveDate>,
    pub vinculo: Vinculo,
    pub ativo: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PagamentoFuncionario {
    pub id: Id,
    pub funcionario_id: Id,
    /// Primeiro dia do mês a que o pagamento se refere.
    pub competencia: NaiveDate,
    pub data: NaiveDate,
    pub valor: Dinheiro,
    pub fgts: Dinheiro,
    pub inss_patronal: Dinheiro,
    /// Reserva para o 13º; não sai do caixa neste pagamento.
    pub provisao_13: Dinheiro,
}

impl PagamentoFuncionario {
    pub fn saida_de_caixa(&self) -> Dinheiro {
        self.valor + self.fgts + self.inss_patronal
    }
}

/// Percentuais sugeridos sobre o pagamento de quem é CLT.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Encargos {
    pub fgts: Percentual,
    pub inss_patronal: Percentual,
    pub provisao_13: Percentual,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ValoresEncargos {
    pub fgts: Dinheiro,
    pub inss_patronal: Dinheiro,
    pub provisao_13: Dinheiro,
}

impl Encargos {
    /// Diaristas e freelancers não têm encargos.
    pub fn calcular(self, vinculo: Vinculo, valor: Dinheiro) -> Result<ValoresEncargos, ErroNumero> {
        if vinculo != Vinculo::Clt {
            return Ok(ValoresEncargos::default());
        }
        Ok(ValoresEncargos {
            fgts: self.fgts.aplicar(valor)?,
            inss_patronal: self.inss_patronal.aplicar(valor)?,
            provisao_13: self.provisao_13.aplicar(valor)?,
        })
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn encargos_so_para_clt() {
        let encargos = Encargos {
            fgts: Percentual::de_centesimos(800),
            inss_patronal: Percentual::ZERO,
            provisao_13: Percentual::de_centesimos(833),
        };
        let salario = Dinheiro::de_centavos(200_000);
        let clt = encargos.calcular(Vinculo::Clt, salario).unwrap();
        assert_eq!(clt.fgts, Dinheiro::de_centavos(16_000));
        assert_eq!(clt.provisao_13, Dinheiro::de_centavos(16_660));
        assert_eq!(encargos.calcular(Vinculo::Diarista, salario), Ok(ValoresEncargos::default()));
    }
}
