use chrono::Datelike;
use eframe::egui::{RichText, ScrollArea, Ui};
use egui_phosphor::regular as icones;

use super::Contexto;
use crate::application::painel::Painel;
use crate::domain::analise::{Observacao, SEMANA, Tom};
use crate::domain::data::{self, nome_do_dia};
use crate::ui::componentes::cartao::{cartao, indicador};
use crate::ui::componentes::grafico;
use crate::ui::tema;

const PERIODOS: [u64; 3] = [30, 60, 90];

pub struct Tela {
    painel: Option<Painel>,
    dias: u64,
    /// Para não repetir o aviso de erro a cada quadro.
    falhou: bool,
}

impl Default for Tela {
    fn default() -> Self {
        Self { painel: None, dias: PERIODOS[0], falhou: false }
    }
}

impl Tela {
    pub fn recarregar(&mut self) {
        self.painel = None;
        self.falhou = false;
    }

    pub fn mostrar(&mut self, ui: &mut Ui, c: &mut Contexto<'_>) {
        if self.painel.is_none() && !self.falhou {
            let resultado = c.app.painel(self.dias);
            self.painel = c.avisos.conferir(resultado);
            self.falhou = self.painel.is_none();
        }
        let Some(p) = &self.painel else { return };
        let mut dias = self.dias;
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            // Espaço para a barra de rolagem não cobrir os cartões.
            ui.set_width(ui.available_width() - 14.0);
            if p.vazio {
                primeiros_passos(ui);
            }
            indicadores(ui, p);
            if !p.observacoes.is_empty() {
                cartao(ui, "O que os números dizem", |ui| {
                    for o in &p.observacoes {
                        observacao(ui, o);
                    }
                });
            }
            graficos(ui, p, &mut dias);
        });
        if dias != self.dias {
            self.dias = dias;
            self.recarregar();
        }
    }
}

fn primeiros_passos(ui: &mut Ui) {
    cartao(ui, "Bem-vindo! Comece por aqui", |ui| {
        ui.label("1. Em Insumos, cadastre as matérias-primas com o custo e o estoque de hoje.");
        ui.label("2. Em Produtos, monte a ficha técnica de cada pizza ou esfiha e defina o preço.");
        ui.label("3. Em Vendas, registre os pedidos. Os gráficos abaixo se preenchem sozinhos.");
    });
}

fn indicadores(ui: &mut Ui, p: &Painel) {
    let mes = data::mes_por_extenso(p.mes.inicio);
    ui.columns(3, |col| {
        let recebido = format!("{mes}. Já recebido: {}", p.mes.receitas);
        indicador(&mut col[0], "Faturamento do mês", &p.desempenho.faturamento().to_string(), &recebido);
        indicador(&mut col[1], "Despesas do mês", &p.mes.despesas.to_string(), "O que já foi pago");
        let resultado = "O que entrou menos o que saiu";
        indicador(&mut col[2], "Lucro líquido", &p.mes.resultado().to_string(), resultado);
    });
    ui.columns(3, |col| {
        let pedidos = quantos_pedidos(p.pedidos as i64);
        indicador(&mut col[0], "Ticket médio", &p.ticket_medio.to_string(), &pedidos);
        let impostos = if p.impostos_incompletos {
            "Incompleto: há alíquotas a informar"
        } else {
            "Ainda fora do lucro"
        };
        indicador(&mut col[1], "Impostos estimados", &p.impostos.to_string(), impostos);
        let margem = p.mes.margem().map_or_else(|| "-".to_owned(), |m| m.to_string());
        indicador(&mut col[2], "Margem", &margem, "Lucro sobre o que entrou");
    });
    ui.add_space(8.0);
}

fn quantos_pedidos(n: i64) -> String {
    if n == 1 { "1 pedido".to_owned() } else { format!("{n} pedidos") }
}

fn observacao(ui: &mut Ui, o: &Observacao) {
    let (icone, cor) = match o.tom {
        Tom::Bom => (icones::TREND_UP, tema::texto_sucesso(ui)),
        Tom::Neutro => (icones::LIGHTBULB, ui.visuals().text_color()),
        Tom::Alerta => (icones::WARNING, tema::texto_erro(ui)),
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().interact_size.y = 20.0;
        ui.label(RichText::new(icone).size(17.0).color(cor));
        ui.add(eframe::egui::Label::new(&o.texto).wrap());
    });
}

fn graficos(ui: &mut Ui, p: &Painel, dias: &mut u64) {
    ui.horizontal(|ui| {
        ui.label("Período:");
        for opcao in PERIODOS {
            ui.selectable_value(dias, opcao, format!("{opcao} dias"));
        }
    });
    cartao(ui, "Entradas e saídas por dia", |ui| grafico::linhas_por_dia(ui, &p.dias));
    cartao(ui, "Pedidos por dia da semana e hora", |ui| grafico::mapa_de_calor(ui, &p.mapa));
    cartao(ui, "Venda média por dia da semana", |ui| {
        let linhas: Vec<_> = SEMANA
            .into_iter()
            .zip(p.media_semana)
            .map(|(dia, media)| (nome_do_dia(dia).to_owned(), media, String::new()))
            .collect();
        grafico::barras_horizontais(ui, &linhas);
    });

    ui.add_space(6.0);
    ui.label(RichText::new(data::mes_por_extenso(p.mes.inicio)).size(18.0).strong());
    ui.columns(2, |col| {
        cartao(&mut col[0], "Para onde foi o dinheiro", |ui| grafico::pizza(ui, &p.despesas_por_categoria));
        cartao(&mut col[1], "Vendas por categoria", |ui| grafico::pizza(ui, &p.vendas_por_categoria));
    });

    ui.add_space(6.0);
    ui.label(RichText::new("Últimos 12 meses").size(18.0).strong());
    cartao(ui, "Receitas e despesas por mês", |ui| grafico::barras_por_mes(ui, &p.meses));
    cartao(ui, "Os 10 dias mais lucrativos", |ui| {
        ui.weak("Vendas menos o custo dos ingredientes.");
        let linhas: Vec<_> = p
            .melhores_dias
            .iter()
            .map(|d| {
                let detalhe = format!("{}, {}", nome_do_dia(d.data.weekday()), quantos_pedidos(d.pedidos));
                (data::escrever(d.data), d.lucro, detalhe)
            })
            .collect();
        grafico::barras_horizontais(ui, &linhas);
    });
}
