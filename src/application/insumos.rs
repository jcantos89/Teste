use chrono::NaiveDate;

use super::Aplicacao;
use super::cadastros::exigir_nome;
use crate::domain::dinheiro::Dinheiro;
use crate::domain::estoque::{MovimentoEstoque, OrigemMovimento, TipoMovimento};
use crate::domain::insumo::{Compra, Fornecedor, Insumo};
use crate::domain::precificacao::{custo_medio_ponderado, custo_medio_sem_compra};
use crate::domain::quantidade::{CustoUnitario, Quantidade};
use crate::domain::texto::{formatar_telefone, normalizar};
use crate::domain::{Id, NOVO};
use crate::erro::{Resultado, invalido};
use crate::infrastructure::repositorios::{compra as compras, insumo as repositorio, log, movimento};

impl Aplicacao {
    pub fn insumos(&self) -> Resultado<Vec<Insumo>> {
        let mut lista = repositorio::listar(&self.conexao)?;
        lista.sort_by_cached_key(|i| normalizar(&i.nome));
        Ok(lista)
    }

    /// Em um insumo novo, `estoque_atual` vira o lançamento de estoque inicial.
    /// Ao editar, ele é ignorado: o saldo só muda por movimentos.
    pub fn salvar_insumo(&mut self, insumo: &Insumo) -> Resultado<Id> {
        let insumo = Insumo { nome: exigir_nome(&insumo.nome)?, ..insumo.clone() };
        if insumo.fator_conversao <= 0
            || insumo.unidade.fator_fixo().is_some_and(|f| f != insumo.fator_conversao)
        {
            return invalido("Informe quantas unidades vêm em cada caixa.");
        }
        if insumo.custo_medio < CustoUnitario::ZERO || insumo.estoque_minimo < Quantidade::ZERO {
            return invalido("Custo e estoque mínimo não podem ser negativos.");
        }
        let agora = self.agora();
        let tx = self.conexao.transaction()?;
        if insumo.id == NOVO {
            if insumo.estoque_atual < Quantidade::ZERO {
                return invalido("O estoque inicial não pode ser negativo.");
            }
            let igual = repositorio::listar(&tx)?
                .into_iter()
                .find(|outro| normalizar(&outro.nome) == normalizar(&insumo.nome));
            if let Some(outro) = igual {
                let situacao = if outro.ativo { "" } else { " (inativo)" };
                return invalido(format!("Já existe o insumo {}{situacao}.", outro.nome));
            }
        } else if let Some(anterior) = repositorio::buscar(&tx, insumo.id)?
            && anterior.unidade.base() != insumo.unidade.base()
            && repositorio::tem_historico(&tx, insumo.id)?
        {
            return invalido(
                "Este insumo já tem histórico: não dá para trocar peso, volume e unidade entre si. Cadastre um novo.",
            );
        }
        let id = repositorio::salvar(&tx, &insumo)?;
        if insumo.id == NOVO && insumo.estoque_atual > Quantidade::ZERO {
            movimento::registrar(
                &tx,
                &MovimentoEstoque {
                    id: NOVO,
                    insumo_id: id,
                    data_hora: agora,
                    tipo: TipoMovimento::Ajuste,
                    quantidade: insumo.estoque_atual,
                    custo_unitario: insumo.custo_medio,
                    origem: OrigemMovimento::Manual,
                    motivo: "Estoque inicial".to_owned(),
                },
            )?;
        }
        tx.commit()?;
        Ok(id)
    }

    pub fn fornecedores(&self) -> Resultado<Vec<Fornecedor>> {
        let mut lista = repositorio::listar_fornecedores(&self.conexao)?;
        lista.sort_by_cached_key(|f| normalizar(&f.nome));
        Ok(lista)
    }

    pub fn salvar_fornecedor(&mut self, fornecedor: &Fornecedor) -> Resultado<Id> {
        let fornecedor = Fornecedor {
            nome: exigir_nome(&fornecedor.nome)?,
            telefone: formatar_telefone(&fornecedor.telefone),
            ..fornecedor.clone()
        };
        repositorio::salvar_fornecedor(&self.conexao, &fornecedor)
    }

    /// Da mais recente para a mais antiga.
    pub fn compras(&self) -> Resultado<Vec<Compra>> {
        compras::listar(&self.conexao)
    }

    /// Grava a compra, dá entrada no estoque e recalcula o custo médio.
    /// O total é sempre a soma dos itens.
    pub fn registrar_compra(&mut self, compra: &Compra) -> Resultado<Id> {
        if compra.itens.is_empty() {
            return invalido("Adicione pelo menos um insumo à compra.");
        }
        if compra.itens.iter().any(|i| i.quantidade <= Quantidade::ZERO || i.valor_total < Dinheiro::ZERO) {
            return invalido("Confira as quantidades e os valores dos itens.");
        }
        if compra.vencimento < compra.data {
            return invalido("O vencimento não pode ser antes da data da compra.");
        }
        let agora = self.agora();
        let compra = Compra { total: compra.itens.iter().map(|i| i.valor_total).sum(), ..compra.clone() };
        let tx = self.conexao.transaction()?;
        let id = compras::inserir(&tx, &compra)?;
        for item in &compra.itens {
            let Some(insumo) = repositorio::buscar(&tx, item.insumo_id)? else {
                return invalido("Um dos insumos da compra não existe mais.");
            };
            let custo_da_compra = CustoUnitario::da_compra(item.valor_total, item.quantidade);
            let medio = custo_medio_ponderado(
                insumo.estoque_atual,
                insumo.custo_medio,
                item.quantidade,
                item.valor_total,
            );
            let (Some(custo), Some(medio)) = (custo_da_compra, medio) else {
                return invalido(format!(
                    "O custo de {} é grande demais. Confira a quantidade.",
                    insumo.nome
                ));
            };
            movimento::registrar(
                &tx,
                &MovimentoEstoque {
                    id: NOVO,
                    insumo_id: insumo.id,
                    data_hora: agora,
                    tipo: TipoMovimento::Entrada,
                    quantidade: item.quantidade,
                    custo_unitario: custo,
                    origem: OrigemMovimento::Compra(id),
                    motivo: String::new(),
                },
            )?;
            let ultimo = compras::ultimo_custo(&tx, insumo.id)?.unwrap_or(custo);
            repositorio::atualizar_custos(&tx, insumo.id, medio, ultimo)?;
        }
        tx.commit()?;
        Ok(id)
    }

    pub fn definir_pagamento_compra(&mut self, id: Id, pago_em: Option<NaiveDate>) -> Resultado<()> {
        compras::definir_pagamento(&self.conexao, id, pago_em)
    }

    /// Retira do estoque o que entrou e desfaz o efeito no custo médio.
    pub fn cancelar_compra(&mut self, compra: &Compra) -> Resultado<()> {
        let agora = self.agora();
        let tx = self.conexao.transaction()?;
        if !compras::cancelar(&tx, compra.id, agora)? {
            return invalido("Esta compra já estava cancelada.");
        }
        for item in &compra.itens {
            let Some(insumo) = repositorio::buscar(&tx, item.insumo_id)? else { continue };
            let medio = custo_medio_sem_compra(
                insumo.estoque_atual,
                insumo.custo_medio,
                item.quantidade,
                item.valor_total,
            );
            movimento::registrar(
                &tx,
                &MovimentoEstoque {
                    id: NOVO,
                    insumo_id: insumo.id,
                    data_hora: agora,
                    tipo: TipoMovimento::Estorno,
                    quantidade: Quantidade::de_milesimos(-item.quantidade.milesimos()),
                    custo_unitario: insumo.custo_medio,
                    origem: OrigemMovimento::Compra(compra.id),
                    motivo: "Compra cancelada".to_owned(),
                },
            )?;
            let ultimo = compras::ultimo_custo(&tx, insumo.id)?.unwrap_or(medio);
            repositorio::atualizar_custos(&tx, insumo.id, medio, ultimo)?;
        }
        log::registrar(&tx, agora, "cancelar", "compra", compra.id, &compra.total.to_string())?;
        tx.commit()?;
        Ok(())
    }
}
