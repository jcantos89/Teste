use super::Aplicacao;
use super::cadastros::exigir_nome;
use crate::domain::data::primeiro_dia_do_mes;
use crate::domain::dinheiro::Dinheiro;
use crate::domain::funcionario::{Encargos, Funcionario, PagamentoFuncionario};
use crate::domain::percentual::Percentual;
use crate::domain::texto::normalizar;
use crate::domain::{Id, NOVO};
use crate::erro::{Resultado, invalido};
use crate::infrastructure::repositorios::{configuracao, funcionario as repositorio, log};

const FGTS: &str = "encargo_fgts";
const INSS: &str = "encargo_inss_patronal";
const PROVISAO_13: &str = "encargo_provisao_13";

impl Aplicacao {
    pub fn funcionarios(&self) -> Resultado<Vec<Funcionario>> {
        let mut lista = repositorio::listar(&self.conexao)?;
        lista.sort_by_cached_key(|f| normalizar(&f.nome));
        Ok(lista)
    }

    pub fn salvar_funcionario(&mut self, funcionario: &Funcionario) -> Resultado<Id> {
        let funcionario = Funcionario { nome: exigir_nome(&funcionario.nome)?, ..funcionario.clone() };
        if funcionario.salario_base < Dinheiro::ZERO {
            return invalido("O salário não pode ser negativo.");
        }
        repositorio::salvar(&self.conexao, &funcionario)
    }

    pub fn encargos(&self) -> Resultado<Encargos> {
        let ler = |chave| -> Resultado<Percentual> {
            let valor = configuracao::ler(&self.conexao, chave)?.and_then(|v| v.parse().ok()).unwrap_or(0);
            Ok(Percentual::de_centesimos(valor))
        };
        Ok(Encargos { fgts: ler(FGTS)?, inss_patronal: ler(INSS)?, provisao_13: ler(PROVISAO_13)? })
    }

    pub fn salvar_encargos(&mut self, encargos: Encargos) -> Resultado<()> {
        let valores =
            [(FGTS, encargos.fgts), (INSS, encargos.inss_patronal), (PROVISAO_13, encargos.provisao_13)];
        if valores.iter().any(|(_, p)| *p < Percentual::ZERO || *p > Percentual::CEM) {
            return invalido("Os percentuais devem ficar entre 0% e 100%.");
        }
        let tx = self.conexao.transaction()?;
        for (chave, percentual) in valores {
            configuracao::gravar(&tx, chave, &percentual.centesimos().to_string())?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn pagamentos(&self, funcionario: Id) -> Resultado<Vec<PagamentoFuncionario>> {
        repositorio::listar_pagamentos(&self.conexao, funcionario)
    }

    pub fn registrar_pagamento(&mut self, pagamento: &PagamentoFuncionario) -> Resultado<Id> {
        let p = pagamento;
        if p.valor <= Dinheiro::ZERO {
            return invalido("Informe um valor maior que zero.");
        }
        if [p.fgts, p.inss_patronal, p.provisao_13].iter().any(|v| *v < Dinheiro::ZERO) {
            return invalido("Os encargos não podem ser negativos.");
        }
        let pagamento =
            PagamentoFuncionario { id: NOVO, competencia: primeiro_dia_do_mes(p.competencia), ..p.clone() };
        repositorio::inserir_pagamento(&self.conexao, &pagamento)
    }

    pub fn excluir_pagamento(&mut self, pagamento: &PagamentoFuncionario) -> Resultado<()> {
        let agora = self.agora();
        let tx = self.conexao.transaction()?;
        repositorio::excluir_pagamento(&tx, pagamento.id)?;
        let detalhe = format!("Funcionário {}: {}", pagamento.funcionario_id, pagamento.valor);
        log::registrar(&tx, agora, "excluir", "pagamento_funcionario", pagamento.id, &detalhe)?;
        tx.commit()?;
        Ok(())
    }
}
