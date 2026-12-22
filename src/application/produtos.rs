use super::Aplicacao;
use super::cadastros::exigir_nome;
use crate::domain::Id;
use crate::domain::dinheiro::Dinheiro;
use crate::domain::percentual::Percentual;
use crate::domain::precificacao::{TabelaDeCustos, custo_mudou, margem_real, preco_sugerido};
use crate::domain::produto::{CategoriaProduto, Produto};
use crate::domain::quantidade::{CustoUnitario, Quantidade};
use crate::domain::texto::normalizar;
use crate::erro::{Resultado, invalido};
use crate::infrastructure::repositorios::{insumo, produto as repositorio};

/// Produto com os valores calculados a partir do custo atual dos insumos.
#[derive(Debug, Clone)]
pub struct ProdutoCalculado {
    pub produto: Produto,
    pub custo: CustoUnitario,
    pub preco_sugerido: Dinheiro,
    /// `None` enquanto não houver preço de venda.
    pub margem_real: Option<Percentual>,
    /// O custo variou desde a última vez em que o preço foi definido.
    pub revisar_preco: bool,
    /// Falta a quantidade de algum ingrediente: o custo é parcial e não serve para sugerir preço.
    pub receita_incompleta: bool,
}

impl Aplicacao {
    pub fn categorias_produto(&self) -> Resultado<Vec<CategoriaProduto>> {
        repositorio::categorias(&self.conexao)
    }

    /// Devolve a categoria existente se já houver uma com o mesmo nome.
    pub fn criar_categoria_produto(&mut self, nova: &CategoriaProduto) -> Resultado<Id> {
        let nome = exigir_nome(&nova.nome)?;
        let igual = self.categorias_produto()?.into_iter().find(|c| normalizar(&c.nome) == normalizar(&nome));
        match igual {
            Some(c) => Ok(c.id),
            None => repositorio::criar_categoria(&self.conexao, &CategoriaProduto { nome, ..nova.clone() }),
        }
    }

    pub fn tabela_de_custos(&self) -> Resultado<TabelaDeCustos> {
        Ok(TabelaDeCustos::nova(&insumo::listar(&self.conexao)?, &repositorio::listar(&self.conexao)?))
    }

    pub fn produtos(&self) -> Resultado<Vec<ProdutoCalculado>> {
        let mut produtos = repositorio::listar(&self.conexao)?;
        produtos.sort_by_cached_key(|p| (normalizar(&p.nome), normalizar(&p.tamanho)));
        let custos = TabelaDeCustos::nova(&insumo::listar(&self.conexao)?, &produtos);
        produtos.into_iter().map(|produto| calcular(&custos, produto)).collect()
    }

    /// Calcula sem gravar, para mostrar o resultado enquanto o usuário edita.
    pub fn simular_produto(custos: &TabelaDeCustos, produto: Produto) -> Resultado<ProdutoCalculado> {
        calcular(custos, produto)
    }

    /// Salvar conta como revisão do preço. Sem preço manual, vale o sugerido.
    /// Quantidade zero na ficha significa "a informar"; até lá, o preço não muda.
    pub fn salvar_produto(&mut self, produto: &Produto) -> Resultado<Id> {
        let nome = exigir_nome(&produto.nome)?;
        if produto.ficha.iter().any(|i| i.quantidade < Quantidade::ZERO) {
            return invalido("As quantidades da ficha técnica não podem ser negativas.");
        }
        let repetido = (1..produto.ficha.len())
            .any(|i| produto.ficha[..i].iter().any(|outro| outro.componente == produto.ficha[i].componente));
        if repetido {
            return invalido("Há um item repetido na ficha técnica. Junte as quantidades em uma linha só.");
        }
        if produto.preco_venda < Dinheiro::ZERO {
            return invalido("O preço não pode ser negativo.");
        }
        let calculado = calcular(&self.tabela_de_custos()?, produto.clone())?;
        let preco_venda = if produto.preco_manual || calculado.receita_incompleta {
            produto.preco_venda
        } else {
            calculado.preco_sugerido
        };
        let produto = Produto {
            nome,
            tamanho: produto.tamanho.trim().to_owned(),
            preco_venda,
            custo_revisado: calculado.custo,
            ..produto.clone()
        };
        let tx = self.conexao.transaction()?;
        let id = repositorio::salvar(&tx, &produto)?;
        tx.commit()?;
        Ok(id)
    }

    pub fn aplicar_preco_sugerido(&mut self, p: &ProdutoCalculado) -> Resultado<()> {
        repositorio::revisar_preco(&self.conexao, p.produto.id, p.preco_sugerido, false, p.custo)
    }

    /// O usuário viu o novo custo e decidiu não mexer no preço.
    pub fn manter_preco(&mut self, p: &ProdutoCalculado) -> Resultado<()> {
        repositorio::revisar_preco(&self.conexao, p.produto.id, p.produto.preco_venda, true, p.custo)
    }
}

fn calcular(custos: &TabelaDeCustos, produto: Produto) -> Resultado<ProdutoCalculado> {
    let custo = custos.custo(produto.id, &produto.ficha)?;
    let sugerido = preco_sugerido(custo, produto.margem_desejada)?;
    let receita_incompleta = custos.receita_incompleta(&produto.ficha);
    Ok(ProdutoCalculado {
        preco_sugerido: if receita_incompleta { Dinheiro::ZERO } else { sugerido },
        margem_real: margem_real(custo, produto.preco_venda).filter(|_| !receita_incompleta),
        revisar_preco: !receita_incompleta && custo_mudou(produto.custo_revisado, custo),
        receita_incompleta,
        custo,
        produto,
    })
}
