use chrono::NaiveDate;
use eframe::egui::{ScrollArea, Ui};
use egui_extras::Column;

use super::Contexto;
use crate::domain::data;
use crate::domain::dinheiro::Dinheiro;
use crate::domain::financeiro::{
    Desempenho, Fluxo, fluxo_diario, fluxo_mensal, por_categoria, um_ano_antes, variacao,
};
use crate::domain::percentual::Percentual;
use crate::erro::Resultado;
use crate::ui::componentes::cartao::{cartao, indicador};
use crate::ui::componentes::lista;
use crate::ui::componentes::periodo::navegar_mes;

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Aba {
    #[default]
    Painel,
    Diario,
    Mensal,
}

#[derive(Default)]
pub struct Tela {
    dados: Option<Dados>,
    mes: Option<NaiveDate>,
    aba: Aba,
}

#[derive(Default)]
struct Dados {
    /// 24 meses, terminando no mês escolhido: permite comparar com o ano anterior.
    meses: Vec<Fluxo>,
    dias: Vec<Fluxo>,
    entradas: Vec<(String, Dinheiro)>,
    saidas: Vec<(String, Dinheiro)>,
    desempenho: Desempenho,
    a_pagar: Dinheiro,
    impostos: Dinheiro,
}

const MESES_COMPARADOS: usize = 12;

fn percentual(p: Option<Percentual>) -> String {
    p.map_or_else(|| "-".to_owned(), |p| p.to_string())
}

/// "+12,00%", com o sinal sempre à vista.
fn com_sinal(p: Option<Percentual>) -> String {
    match p {
        Some(p) if p > Percentual::ZERO => format!("+{p}"),
        outro => percentual(outro),
    }
}

impl Tela {
    pub fn recarregar(&mut self) {
        self.dados = None;
    }

    fn carregar(c: &Contexto<'_>, mes: NaiveDate) -> Resultado<Dados> {
        let fim = data::ultimo_dia_do_mes(mes);
        let caixa = c.app.caixa(data::somar_meses(mes, -23, 1), fim)?;
        let do_mes: Vec<_> = caixa.iter().filter(|l| l.data >= mes).cloned().collect();
        let despesas = c.app.despesas_do_mes(mes)?;
        Ok(Dados {
            meses: fluxo_mensal(&caixa, mes, 24),
            dias: fluxo_diario(&do_mes, mes, fim),
            entradas: por_categoria(&do_mes, true),
            saidas: por_categoria(&do_mes, false),
            desempenho: c.app.desempenho(mes, fim)?,
            a_pagar: despesas.iter().filter(|d| d.pago_em.is_none()).map(|d| d.valor).sum(),
            impostos: c.app.impostos_do_mes(mes)?.total,
        })
    }

    pub fn mostrar(&mut self, ui: &mut Ui, c: &mut Contexto<'_>) {
        let mut mes = *self.mes.get_or_insert(data::primeiro_dia_do_mes(c.app.hoje()));
        if self.dados.is_none() {
            let carregados = Self::carregar(c, mes);
            self.dados = Some(c.avisos.conferir(carregados).unwrap_or_default());
        }
        lista::abas(
            ui,
            &mut self.aba,
            &[(Aba::Painel, "Painel do mês"), (Aba::Diario, "Dia a dia"), (Aba::Mensal, "Mês a mês")],
        );
        let mudou = ui.horizontal(|ui| navegar_mes(ui, &mut mes)).inner;
        self.mes = Some(mes);
        ui.add_space(6.0);
        if let Some(dados) = &self.dados {
            match self.aba {
                Aba::Painel => painel(ui, dados),
                Aba::Diario => diario(ui, &dados.dias),
                Aba::Mensal => mensal(ui, &dados.meses),
            }
        }
        if mudou {
            self.dados = None;
        }
    }
}

fn painel(ui: &mut Ui, d: &Dados) {
    let Some(mes) = d.meses.last() else { return };
    let anterior = d.meses.iter().rev().nth(1);
    let ano_passado = d.meses.iter().rev().nth(12);
    let comparar = |valor: fn(&Fluxo) -> Dinheiro| match anterior.and_then(|a| variacao(valor(mes), valor(a)))
    {
        Some(v) => format!("{} sobre o mês anterior", com_sinal(Some(v))),
        None => "Sem mês anterior para comparar".to_owned(),
    };
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        ui.columns(4, |col| {
            indicador(&mut col[0], "Entrou", &mes.receitas.to_string(), &comparar(|f| f.receitas));
            indicador(&mut col[1], "Saiu", &mes.despesas.to_string(), &comparar(|f| f.despesas));
            indicador(
                &mut col[2],
                "Resultado",
                &mes.resultado().to_string(),
                "O que entrou menos o que saiu",
            );
            indicador(&mut col[3], "Margem", &percentual(mes.margem()), "Resultado sobre o que entrou");
        });
        ui.add_space(8.0);
        ui.columns(4, |col| {
            let bruta = format!("Sobra {} das vendas", percentual(d.desempenho.margem_bruta()));
            indicador(
                &mut col[0],
                "Vendido no mês",
                &d.desempenho.vendas.to_string(),
                "Inclui o fiado ainda não pago",
            );
            indicador(&mut col[1], "Custo dos ingredientes", &d.desempenho.custo.to_string(), &bruta);
            indicador(&mut col[2], "Despesas a pagar", &d.a_pagar.to_string(), "Vencem neste mês");
            indicador(&mut col[3], "Impostos estimados", &d.impostos.to_string(), "Ainda fora do resultado");
        });
        ui.add_space(8.0);
        if let Some(v) = ano_passado.and_then(|a| variacao(mes.receitas, a.receitas)) {
            ui.label(format!("Entradas em relação ao mesmo mês do ano anterior: {}", com_sinal(Some(v))));
        }
        ui.columns(2, |col| {
            for (i, titulo, lista) in [(0, "De onde veio", &d.entradas), (1, "Para onde foi", &d.saidas)] {
                cartao(&mut col[i], titulo, |ui| {
                    if lista.is_empty() {
                        ui.weak("Nada neste mês.");
                    }
                    let total: Dinheiro = lista.iter().map(|(_, v)| *v).sum();
                    for (nome, valor) in lista {
                        ui.horizontal(|ui| {
                            ui.label(nome);
                            let direita = eframe::egui::Layout::right_to_left(eframe::egui::Align::Center);
                            ui.with_layout(direita, |ui| {
                                ui.label(format!(
                                    "{valor}  ({})",
                                    percentual(Percentual::razao(*valor, total))
                                ));
                            });
                        });
                    }
                });
            }
        });
    });
}

fn valor_colorido(ui: &mut Ui, valor: Dinheiro) {
    if valor == Dinheiro::ZERO {
        ui.weak(valor.to_string());
    } else {
        lista::etiqueta(ui, &valor.to_string(), valor < Dinheiro::ZERO);
    }
}

fn diario(ui: &mut Ui, dias: &[Fluxo]) {
    let acumulado: Vec<Dinheiro> = dias
        .iter()
        .scan(Dinheiro::ZERO, |soma, dia| {
            *soma += dia.resultado();
            Some(*soma)
        })
        .collect();
    lista::tabela(
        ui,
        "diario",
        &[
            ("Dia", Column::exact(120.0)),
            ("Entrou", Column::remainder().at_least(120.0)),
            ("Saiu", Column::remainder().at_least(120.0)),
            ("Resultado do dia", Column::remainder().at_least(130.0)),
            ("Acumulado no mês", Column::remainder().at_least(130.0)),
        ],
        dias.len(),
        "",
        |linha, i| {
            let d = &dias[i];
            lista::texto(linha, data::escrever(d.inicio));
            lista::texto(linha, d.receitas.to_string());
            lista::texto(linha, d.despesas.to_string());
            linha.col(|ui| valor_colorido(ui, d.resultado()));
            linha.col(|ui| valor_colorido(ui, acumulado[i]));
        },
    );
}

fn mensal(ui: &mut Ui, meses: &[Fluxo]) {
    ui.weak("As comparações usam o que entrou no caixa.");
    let quantos = MESES_COMPARADOS.min(meses.len());
    lista::tabela(
        ui,
        "mensal",
        &[
            ("Mês", Column::remainder().at_least(130.0)),
            ("Entrou", Column::exact(120.0)),
            ("Saiu", Column::exact(120.0)),
            ("Resultado", Column::exact(120.0)),
            ("Margem", Column::exact(80.0)),
            ("Mês anterior", Column::exact(100.0)),
            ("Ano anterior", Column::exact(100.0)),
        ],
        quantos,
        "",
        |linha, i| {
            // Do mais recente para o mais antigo.
            let indice = meses.len() - 1 - i;
            let m = &meses[indice];
            let comparar =
                |outro: Option<&Fluxo>| com_sinal(outro.and_then(|o| variacao(m.receitas, o.receitas)));
            let ano_anterior = meses.iter().find(|o| o.inicio == um_ano_antes(m.inicio));
            lista::texto(linha, data::mes_por_extenso(m.inicio));
            lista::texto(linha, m.receitas.to_string());
            lista::texto(linha, m.despesas.to_string());
            linha.col(|ui| valor_colorido(ui, m.resultado()));
            lista::texto(linha, percentual(m.margem()));
            lista::texto(linha, comparar(indice.checked_sub(1).and_then(|a| meses.get(a))));
            lista::texto(linha, comparar(ano_anterior));
        },
    );
}
