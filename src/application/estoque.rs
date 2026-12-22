use chrono::NaiveDate;

use super::Aplicacao;
use super::vendas::dia_seguinte;
use crate::domain::estoque::{
    LancamentoManual, LinhaExtrato, MovimentoEstoque, OrigemMovimento, TipoMovimento,
};
use crate::domain::quantidade::Quantidade;
use crate::domain::{Id, NOVO};
use crate::erro::{Resultado, invalido};
use crate::infrastructure::repositorios::{insumo as insumos, movimento as repositorio};

impl Aplicacao {
    pub fn lancar_no_estoque(
        &mut self,
        insumo: Id,
        lancamento: LancamentoManual,
        motivo: &str,
    ) -> Resultado<()> {
        let agora = self.agora();
        let tx = self.conexao.transaction()?;
        let Some(insumo) = insumos::buscar(&tx, insumo)? else {
            return invalido("Este insumo não existe mais.");
        };
        let (tipo, quantidade, padrao) = match lancamento {
            LancamentoManual::Perda(q) | LancamentoManual::Saida(q) if q <= Quantidade::ZERO => {
                return invalido("Informe uma quantidade maior que zero.");
            }
            LancamentoManual::Perda(q) => (TipoMovimento::Perda, q.negada(), "Perda"),
            LancamentoManual::Saida(q) => (TipoMovimento::Saida, q.negada(), "Baixa manual"),
            LancamentoManual::Contagem(q) if q < Quantidade::ZERO => {
                return invalido("A contagem não pode ser negativa.");
            }
            LancamentoManual::Contagem(q) => {
                let diferenca = q.milesimos() - insumo.estoque_atual.milesimos();
                if diferenca == 0 {
                    return invalido("O estoque já está com essa quantidade.");
                }
                (TipoMovimento::Ajuste, Quantidade::de_milesimos(diferenca), "Contagem de estoque")
            }
        };
        let motivo = if motivo.trim().is_empty() { padrao } else { motivo.trim() };
        repositorio::registrar(
            &tx,
            &MovimentoEstoque {
                id: NOVO,
                insumo_id: insumo.id,
                data_hora: agora,
                tipo,
                quantidade,
                custo_unitario: insumo.custo_medio,
                origem: OrigemMovimento::Manual,
                motivo: motivo.to_owned(),
            },
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Movimentos do período, incluindo as duas datas. Sem insumo, traz todos.
    pub fn extrato_do_estoque(
        &self,
        insumo: Option<Id>,
        de: NaiveDate,
        ate: NaiveDate,
    ) -> Resultado<Vec<LinhaExtrato>> {
        repositorio::extrato(&self.conexao, insumo, de, dia_seguinte(ate))
    }
}
