use chrono::NaiveDate;

use super::Id;
use super::dinheiro::Dinheiro;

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
