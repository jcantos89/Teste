use std::collections::HashMap;
use std::path::Path;

use chrono::NaiveDate;

use super::Aplicacao;
use super::cadastros::Lista;
use crate::domain::Id;
use crate::domain::cnpj;
use crate::domain::data::{self, mes_por_extenso, primeiro_dia_do_mes, ultimo_dia_do_mes};
use crate::domain::dinheiro::Dinheiro;
use crate::domain::enum_codigo;
use crate::domain::financeiro::{fluxo_mensal, por_categoria};
use crate::domain::percentual::Percentual;
use crate::domain::quantidade::Quantidade;
use crate::domain::venda::{ResumoVendas, StatusVenda, Venda};
use crate::erro::Resultado;
use crate::infrastructure::pdf::{self, Bloco};
use crate::infrastructure::planilha::{Planilha, texto, valor};
use crate::infrastructure::repositorios::despesa;

enum_codigo! {
    Relatorio {
        Vendas => "vendas", "Vendas";
        Despesas => "despesas", "Despesas";
        Insumos => "insumos", "Insumos";
        Clientes => "clientes", "Clientes";
    }
}

impl Relatorio {
    /// Insumos e clientes mostram a situação de hoje.
    pub fn usa_periodo(self) -> bool {
        matches!(self, Self::Vendas | Self::Despesas)
    }
}

/// Custo dos ingredientes no momento da venda.
fn custo(venda: &Venda) -> Dinheiro {
    venda.itens.iter().filter_map(|i| i.custo_unitario.total(i.quantidade).ok()).sum()
}

fn dia(data: Option<NaiveDate>) -> String {
    data.map(data::escrever).unwrap_or_default()
}

fn percentual(p: Option<Percentual>) -> String {
    p.map_or_else(|| "-".to_owned(), |p| p.to_string())
}

impl Aplicacao {
    /// Grava o CSV e devolve quantas linhas ele tem.
    pub fn exportar(
        &self,
        tipo: Relatorio,
        de: NaiveDate,
        ate: NaiveDate,
        caminho: &Path,
    ) -> Resultado<usize> {
        let planilha = match tipo {
            Relatorio::Vendas => self.planilha_de_vendas(de, ate)?,
            Relatorio::Despesas => self.planilha_de_despesas(de, ate)?,
            Relatorio::Insumos => self.planilha_de_insumos()?,
            Relatorio::Clientes => self.planilha_de_clientes()?,
        };
        planilha.gravar(caminho)?;
        Ok(planilha.linhas.len())
    }

    fn planilha_de_vendas(&self, de: NaiveDate, ate: NaiveDate) -> Resultado<Planilha> {
        let clientes: HashMap<Id, String> = self.clientes()?.into_iter().map(|c| (c.id, c.nome)).collect();
        let vendas = self.vendas(de, ate)?;
        let linhas = vendas.iter().rev().map(|v| {
            let situacao = match &v.status {
                StatusVenda::Concluida => "Concluída".to_owned(),
                StatusVenda::Cancelada { motivo, .. } => format!("Cancelada: {motivo}"),
            };
            let cliente = v.cliente_id.and_then(|id| clientes.get(&id)).map_or("", String::as_str);
            vec![
                v.id.to_string(),
                data::escrever(v.data_hora.date()),
                v.data_hora.format("%H:%M").to_string(),
                texto(cliente),
                v.canal.rotulo().to_owned(),
                v.forma_pagamento.rotulo().to_owned(),
                texto(&v.itens_em_texto()),
                valor(v.desconto),
                valor(v.taxa_entrega),
                valor(v.total),
                valor(custo(v)),
                situacao,
            ]
        });
        Ok(Planilha {
            cabecalho: &[
                "Nº",
                "Data",
                "Hora",
                "Cliente",
                "Canal",
                "Pagamento",
                "Itens",
                "Desconto",
                "Taxa de entrega",
                "Total",
                "Custo dos ingredientes",
                "Situação",
            ],
            linhas: linhas.collect(),
        })
    }

    fn planilha_de_despesas(&self, de: NaiveDate, ate: NaiveDate) -> Resultado<Planilha> {
        let categorias: HashMap<Id, String> =
            self.itens_da_lista(Lista::CategoriaDespesa)?.into_iter().collect();
        let linhas = despesa::listar(&self.conexao, de, ate)?.into_iter().map(|d| {
            vec![
                data::escrever(d.vencimento),
                dia(d.pago_em),
                texto(categorias.get(&d.categoria_id).map_or("", String::as_str)),
                texto(&d.descricao),
                valor(d.valor),
                texto(&d.observacoes),
            ]
        });
        Ok(Planilha {
            cabecalho: &["Vencimento", "Pago em", "Categoria", "Descrição", "Valor", "Observações"],
            linhas: linhas.collect(),
        })
    }

    fn planilha_de_insumos(&self) -> Resultado<Planilha> {
        let categorias: HashMap<Id, String> =
            self.itens_da_lista(Lista::CategoriaInsumo)?.into_iter().collect();
        let linhas = self.insumos()?.into_iter().filter(|i| i.ativo).map(|i| {
            let quantidade = |q: Quantidade| q.escrever(i.fator_conversao).replace('.', "");
            vec![
                texto(&i.nome),
                texto(categorias.get(&i.categoria_id).map_or("", String::as_str)),
                i.unidade.codigo().to_owned(),
                valor(i.custo_medio.preco_por(i.fator_conversao).unwrap_or_default()),
                quantidade(i.estoque_atual),
                quantidade(i.estoque_minimo),
                valor(i.valor_em_estoque()),
                if i.estoque_baixo() { "Sim" } else { "Não" }.to_owned(),
            ]
        });
        Ok(Planilha {
            cabecalho: &[
                "Nome",
                "Categoria",
                "Unidade",
                "Custo médio",
                "Estoque",
                "Estoque mínimo",
                "Valor em estoque",
                "Estoque baixo",
            ],
            linhas: linhas.collect(),
        })
    }

    fn planilha_de_clientes(&self) -> Resultado<Planilha> {
        let historico = self.historico_dos_clientes()?;
        let regra = self.regra_de_fidelidade()?;
        let linhas = self.clientes()?.into_iter().filter(|c| c.ativo).map(|c| {
            let h = historico.get(&c.id).copied().unwrap_or_default();
            let tags: Vec<&str> = c.tags.iter().map(|t| t.nome.as_str()).collect();
            vec![
                texto(&c.nome),
                texto(&c.telefone),
                texto(&c.endereco),
                texto(&c.bairro),
                c.aniversario.map(data::escrever_aniversario).unwrap_or_default(),
                texto(&tags.join(", ")),
                if regra.fiel(c.fiel, &h) { "Sim" } else { "Não" }.to_owned(),
                h.pedidos.to_string(),
                valor(h.total),
                valor(h.ticket_medio()),
                dia(h.ultima.map(|u| u.date())),
                texto(&c.observacoes),
            ]
        });
        Ok(Planilha {
            cabecalho: &[
                "Nome",
                "Telefone",
                "Endereço",
                "Bairro",
                "Aniversário",
                "Tags",
                "Cliente fiel",
                "Pedidos",
                "Total gasto",
                "Ticket médio",
                "Último pedido",
                "Observações",
            ],
            linhas: linhas.collect(),
        })
    }

    /// Resumo do mês de `mes` em PDF.
    pub fn relatorio_do_mes(&self, mes: NaiveDate, caminho: &Path) -> Resultado<()> {
        let (de, ate) = (primeiro_dia_do_mes(mes), ultimo_dia_do_mes(mes));
        let caixa = self.caixa(de, ate)?;
        let desempenho = self.desempenho(de, ate)?;
        let impostos = self.impostos_do_mes(mes)?;
        let vendas = ResumoVendas::de(&self.vendas(de, ate)?);
        let linha = |rotulo: &str, valor: Dinheiro| Bloco::Linha(rotulo.to_owned(), valor.to_string());
        let total = |rotulo: &str, valor: Dinheiro| Bloco::Total(rotulo.to_owned(), valor.to_string());

        let mut b = vec![Bloco::Titulo(self.nome_estabelecimento()?)];
        let numero = self.cnpj()?;
        if !numero.is_empty() {
            b.push(Bloco::Nota(format!("CNPJ {}", cnpj::formatar(&numero))));
        }
        b.push(Bloco::Nota(format!("Relatório de {}", mes_por_extenso(mes))));

        b.push(Bloco::Secao("Resultado do caixa".to_owned()));
        for fluxo in fluxo_mensal(&caixa, mes, 1) {
            b.push(linha("Entrou", fluxo.receitas));
            b.push(linha("Saiu", fluxo.despesas));
            b.push(total("Resultado", fluxo.resultado()));
            b.push(Bloco::Linha("Margem".to_owned(), percentual(fluxo.margem())));
        }

        b.push(Bloco::Secao("Vendas".to_owned()));
        b.push(Bloco::Linha("Pedidos".to_owned(), vendas.quantidade.to_string()));
        b.push(linha("Total vendido, pago ou no fiado", vendas.total));
        b.push(linha("Ticket médio", vendas.ticket_medio));
        b.push(linha("Custo dos ingredientes vendidos", desempenho.custo));
        b.push(Bloco::Linha(
            "Sobra depois dos ingredientes".to_owned(),
            percentual(desempenho.margem_bruta()),
        ));

        let produtos: HashMap<Id, String> =
            self.produtos()?.into_iter().map(|p| (p.produto.id, p.produto.nome_completo())).collect();
        if !vendas.mais_vendidos.is_empty() {
            b.push(Bloco::Secao("Mais vendidos".to_owned()));
        }
        for (id, quantidade) in vendas.mais_vendidos.iter().take(10) {
            let nome = produtos.get(id).cloned().unwrap_or_default();
            b.push(Bloco::Linha(nome, quantidade.escrever(1)));
        }

        for (titulo, entrada) in [("Entradas por categoria", true), ("Saídas por categoria", false)] {
            let categorias = por_categoria(&caixa, entrada);
            if !categorias.is_empty() {
                b.push(Bloco::Secao(titulo.to_owned()));
            }
            b.extend(categorias.into_iter().map(|(nome, v)| Bloco::Linha(nome, v.to_string())));
        }

        b.push(Bloco::Secao("Impostos estimados".to_owned()));
        b.push(linha("Faturamento considerado", impostos.faturamento));
        for l in &impostos.linhas {
            let valor = l.valor.map_or_else(|| "a informar".to_owned(), |v| v.to_string());
            b.push(Bloco::Linha(l.tributo.descricao(), valor));
        }
        b.push(total("Total estimado", impostos.total));
        b.push(Bloco::Nota(
            "Estimativa com as alíquotas cadastradas no programa; não substitui a apuração do contador. \
             Ela só entra no resultado do caixa quando o imposto é pago e lançado nas despesas."
                .to_owned(),
        ));
        pdf::gravar(caminho, &b)
    }
}
