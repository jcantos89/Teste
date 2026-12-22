use chrono::{Days, NaiveDate};

use super::Aplicacao;
use crate::domain::analise::{
    DiaLucrativo, MapaDeCalor, Observacao, Situacao, VendasDaHora, dias_mais_lucrativos,
    media_por_dia_da_semana, observar,
};
use crate::domain::data::{primeiro_dia_do_mes, somar_meses, ultimo_dia_do_mes};
use crate::domain::dinheiro::Dinheiro;
use crate::domain::financeiro::{Desempenho, Fluxo, fluxo_diario, fluxo_mensal, por_categoria};
use crate::domain::imposto::RegimeTributario;
use crate::domain::venda::{FiadoEmAberto, ResumoVendas};
use crate::erro::Resultado;
use crate::infrastructure::repositorios::fluxo;

const DIAS_DOS_PADROES: u64 = 90;

/// Tudo o que o dashboard mostra.
#[derive(Debug, Clone)]
pub struct Painel {
    /// Verdadeiro enquanto não há nenhum movimento registrado.
    pub vazio: bool,
    pub mes: Fluxo,
    pub desempenho: Desempenho,
    pub ticket_medio: Dinheiro,
    pub pedidos: usize,
    pub impostos: Dinheiro,
    pub impostos_incompletos: bool,
    /// Um item por dia do período escolhido.
    pub dias: Vec<Fluxo>,
    /// Os últimos 12 meses.
    pub meses: Vec<Fluxo>,
    pub despesas_por_categoria: Vec<(String, Dinheiro)>,
    pub vendas_por_categoria: Vec<(String, Dinheiro)>,
    pub melhores_dias: Vec<DiaLucrativo>,
    /// Venda média, de segunda a domingo, no período escolhido.
    pub media_semana: [Dinheiro; 7],
    pub mapa: MapaDeCalor,
    pub observacoes: Vec<Observacao>,
}

impl Aplicacao {
    /// `dias` é o tamanho do período dos gráficos diários, terminando hoje.
    pub fn painel(&self, dias: u64) -> Resultado<Painel> {
        let hoje = self.hoje();
        let inicio_do_mes = primeiro_dia_do_mes(hoje);
        let inicio_do_ano = somar_meses(hoje, -11, 1);
        let inicio = hoje.checked_sub_days(Days::new(dias.saturating_sub(1))).unwrap_or(hoje);

        let caixa = self.caixa(inicio_do_ano, hoje)?;
        let do_mes: Vec<_> = caixa.iter().filter(|l| l.data >= inicio_do_mes).cloned().collect();
        let meses = fluxo_mensal(&caixa, hoje, 12);
        let mes = meses.last().copied().unwrap_or(Fluxo {
            inicio: inicio_do_mes,
            receitas: Dinheiro::ZERO,
            despesas: Dinheiro::ZERO,
        });

        let vendas = fluxo::vendas_por_hora(&self.conexao, inicio_do_ano, hoje)?;
        let do_periodo: Vec<VendasDaHora> = vendas.iter().filter(|v| v.data >= inicio).copied().collect();
        let primeira = vendas.iter().map(|v| v.data).min();
        // Dias antes da primeira venda não contam como fracos, nem hoje, que ainda não acabou.
        let ontem = hoje.checked_sub_days(Days::new(1)).unwrap_or(hoje);
        let ate = if primeira.is_some_and(|p| p < hoje) { ontem } else { hoje };
        let media_desde =
            |de: NaiveDate| media_por_dia_da_semana(&vendas, primeira.map_or(de, |p| p.max(de)), ate);
        // As observações olham sempre 90 dias, para não mudarem com o período dos gráficos.
        let inicio_dos_padroes = hoje.checked_sub_days(Days::new(DIAS_DOS_PADROES - 1)).unwrap_or(hoje);
        let dos_padroes: Vec<VendasDaHora> =
            vendas.iter().filter(|v| v.data >= inicio_dos_padroes).copied().collect();

        let resumo = ResumoVendas::de(&self.vendas(inicio_do_mes, hoje)?);
        let desempenho = self.desempenho(inicio_do_mes, hoje)?;
        let impostos = self.impostos_do_mes(hoje)?;
        let produtos = self.produtos()?;
        let mais_vendido = resumo.mais_vendidos.first().and_then(|(id, _)| {
            produtos.iter().find(|p| p.produto.id == *id).map(|p| p.produto.nome_completo())
        });

        let situacao = Situacao {
            media_semana: media_desde(inicio_dos_padroes),
            mapa: MapaDeCalor::de(&dos_padroes),
            dias_de_historico: primeira.map_or(0, |p| (hoje - p).num_days()),
            mes: desempenho,
            mes_passado: self.mesmo_trecho_do_mes_passado(hoje)?,
            mais_vendido,
            estoque_baixo: self.insumos()?.iter().filter(|i| i.ativo && i.estoque_baixo()).count(),
            precos_a_revisar: produtos.iter().filter(|p| p.produto.ativo && p.revisar_preco).count(),
            despesas_atrasadas: self
                .despesas_do_mes(hoje)?
                .iter()
                .filter(|d| d.pago_em.is_none() && d.vencimento < hoje)
                .map(|d| d.valor)
                .sum(),
            limite_mei: if self.regime()? == RegimeTributario::Mei {
                self.limite_mei()?.aviso()
            } else {
                None
            },
            fiado: self.fiados_em_aberto()?.iter().map(FiadoEmAberto::saldo).sum(),
        };
        Ok(Painel {
            vazio: caixa.is_empty() && vendas.is_empty(),
            mes,
            desempenho,
            ticket_medio: resumo.ticket_medio,
            pedidos: resumo.quantidade,
            impostos: impostos.total,
            impostos_incompletos: impostos.incompleta(),
            dias: fluxo_diario(&caixa, inicio, hoje),
            meses,
            despesas_por_categoria: por_categoria(&do_mes, false),
            vendas_por_categoria: fluxo::vendas_por_categoria(&self.conexao, inicio_do_mes, hoje)?,
            melhores_dias: dias_mais_lucrativos(&vendas, 10),
            media_semana: media_desde(inicio),
            mapa: MapaDeCalor::de(&do_periodo),
            observacoes: observar(&situacao),
        })
    }

    /// Do dia 1 até o mesmo dia do mês passado: comparar com o mês inteiro sempre pareceria queda.
    fn mesmo_trecho_do_mes_passado(&self, hoje: NaiveDate) -> Resultado<Desempenho> {
        use chrono::Datelike;
        let de = somar_meses(hoje, -1, 1);
        let ate = if hoje == ultimo_dia_do_mes(hoje) {
            ultimo_dia_do_mes(de)
        } else {
            somar_meses(hoje, -1, hoje.day())
        };
        self.desempenho(de, ate)
    }
}
