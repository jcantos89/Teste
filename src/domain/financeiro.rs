//! Números do caixa: o que entrou, o que saiu e o que sobrou.

use std::collections::{BTreeMap, HashMap};

use chrono::{Days, NaiveDate};

use super::data::{primeiro_dia_do_mes, somar_meses};
use super::dinheiro::Dinheiro;
use super::percentual::Percentual;

/// Soma do que entrou ou saiu em um dia, em uma categoria.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lancamento {
    pub data: NaiveDate,
    pub entrada: bool,
    pub categoria: String,
    pub valor: Dinheiro,
}

/// Entradas e saídas de um dia ou mês, que começa em `inicio`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fluxo {
    pub inicio: NaiveDate,
    pub receitas: Dinheiro,
    pub despesas: Dinheiro,
}

impl Fluxo {
    pub fn resultado(&self) -> Dinheiro {
        self.receitas - self.despesas
    }

    pub fn margem(&self) -> Option<Percentual> {
        Percentual::razao(self.resultado(), self.receitas)
    }

    fn somar(&mut self, l: &Lancamento) {
        if l.entrada {
            self.receitas += l.valor;
        } else {
            self.despesas += l.valor;
        }
    }
}

fn agrupar(
    lancamentos: &[Lancamento],
    inicios: impl Iterator<Item = NaiveDate>,
    grupo: impl Fn(NaiveDate) -> NaiveDate,
) -> Vec<Fluxo> {
    let mut fluxos: Vec<Fluxo> =
        inicios.map(|inicio| Fluxo { inicio, receitas: Dinheiro::ZERO, despesas: Dinheiro::ZERO }).collect();
    let posicao: HashMap<NaiveDate, usize> = fluxos.iter().enumerate().map(|(i, f)| (f.inicio, i)).collect();
    for l in lancamentos {
        if let Some(fluxo) = posicao.get(&grupo(l.data)).and_then(|&i| fluxos.get_mut(i)) {
            fluxo.somar(l);
        }
    }
    fluxos
}

/// Um item por dia, inclusive os sem movimento.
pub fn fluxo_diario(lancamentos: &[Lancamento], de: NaiveDate, ate: NaiveDate) -> Vec<Fluxo> {
    agrupar(lancamentos, de.iter_days().take_while(|d| *d <= ate), |data| data)
}

/// Um item por mês, terminando no mês de `ultimo`.
pub fn fluxo_mensal(lancamentos: &[Lancamento], ultimo: NaiveDate, quantos: i32) -> Vec<Fluxo> {
    let meses = (0..quantos).rev().map(|atras| somar_meses(ultimo, -atras, 1));
    agrupar(lancamentos, meses, primeiro_dia_do_mes)
}

/// Total por categoria, do maior para o menor.
pub fn por_categoria(lancamentos: &[Lancamento], entrada: bool) -> Vec<(String, Dinheiro)> {
    let mut soma: BTreeMap<&str, Dinheiro> = BTreeMap::new();
    for l in lancamentos.iter().filter(|l| l.entrada == entrada) {
        *soma.entry(&l.categoria).or_default() += l.valor;
    }
    let mut lista: Vec<_> = soma.into_iter().map(|(nome, valor)| (nome.to_owned(), valor)).collect();
    lista.sort_by_key(|(_, valor)| std::cmp::Reverse(*valor));
    lista
}

/// Quanto `atual` cresceu em relação a `anterior`; `None` se não há com o que comparar.
pub fn variacao(atual: Dinheiro, anterior: Dinheiro) -> Option<Percentual> {
    if anterior <= Dinheiro::ZERO {
        return None;
    }
    Percentual::razao(atual - anterior, anterior)
}

/// Valor vendido no período, pago ou não, e o custo dos ingredientes usados.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Desempenho {
    pub vendas: Dinheiro,
    pub outras_receitas: Dinheiro,
    pub custo: Dinheiro,
}

impl Desempenho {
    /// Base dos impostos: tudo o que foi vendido, mesmo que ainda não recebido.
    pub fn faturamento(&self) -> Dinheiro {
        self.vendas + self.outras_receitas
    }

    /// Parte das vendas que sobra depois dos ingredientes.
    pub fn margem_bruta(&self) -> Option<Percentual> {
        Percentual::razao(self.vendas - self.custo, self.vendas)
    }
}

/// O mesmo dia do ano anterior; 29/02 vira 28/02.
pub fn um_ano_antes(data: NaiveDate) -> NaiveDate {
    use chrono::Datelike;
    data.with_year(data.year() - 1)
        .or_else(|| data.checked_sub_days(Days::new(1))?.with_year(data.year() - 1))
        .unwrap_or(data)
}

#[cfg(test)]
mod testes {
    use super::*;

    fn dia(texto: &str) -> NaiveDate {
        texto.parse().unwrap()
    }

    fn l(data: &str, entrada: bool, categoria: &str, centavos: i64) -> Lancamento {
        Lancamento {
            data: dia(data),
            entrada,
            categoria: categoria.into(),
            valor: Dinheiro::de_centavos(centavos),
        }
    }

    fn exemplo() -> Vec<Lancamento> {
        vec![
            l("2026-01-31", true, "Vendas", 10_000),
            l("2026-02-01", true, "Vendas", 20_000),
            l("2026-02-01", false, "Insumos", 5_000),
            l("2026-02-03", false, "Aluguel", 9_000),
            l("2026-02-03", false, "Insumos", 1_000),
        ]
    }

    #[test]
    fn fluxo_diario_inclui_dias_parados() {
        let dias = fluxo_diario(&exemplo(), dia("2026-02-01"), dia("2026-02-03"));
        let resultados: Vec<i64> = dias.iter().map(|d| d.resultado().centavos()).collect();
        assert_eq!(resultados, [15_000, 0, -10_000]);
        assert_eq!(dias[1].margem(), None);
    }

    #[test]
    fn fluxo_mensal_atravessa_o_ano() {
        let meses = fluxo_mensal(&exemplo(), dia("2026-02-20"), 3);
        assert_eq!(meses[0].inicio, dia("2025-12-01"));
        let resultados: Vec<i64> = meses.iter().map(|d| d.resultado().centavos()).collect();
        assert_eq!(resultados, [0, 10_000, 5_000]);
        assert_eq!(meses[2].margem(), Some(Percentual::de_centesimos(2500)));
    }

    #[test]
    fn categorias_e_variacao() {
        let nomes: Vec<_> =
            por_categoria(&exemplo(), false).into_iter().map(|(n, v)| (n, v.centavos())).collect();
        assert_eq!(nomes, [("Aluguel".to_owned(), 9_000), ("Insumos".to_owned(), 6_000)]);
        let c = Dinheiro::de_centavos;
        assert_eq!(variacao(c(150), c(100)), Some(Percentual::de_centesimos(5000)));
        assert_eq!(variacao(c(50), c(100)), Some(Percentual::de_centesimos(-5000)));
        assert_eq!(variacao(c(50), c(0)), None);
        assert_eq!(um_ano_antes(dia("2028-02-29")), dia("2027-02-28"));
    }
}
