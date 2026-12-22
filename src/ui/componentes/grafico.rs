//! Gráficos do dashboard. Só aqui o dinheiro vira `f64`, e apenas para posicionar o desenho.

use std::f32::consts::TAU;

use eframe::egui::{
    self, Align2, Color32, FontId, Mesh, Pos2, Rect, Response, RichText, Sense, Shape, Stroke, StrokeKind,
    Ui, pos2, vec2,
};
use egui_plot::{Bar, BarChart, GridMark, HoverPosition, Line, Plot, PlotPoints};

use crate::domain::analise::{MapaDeCalor, SEMANA};
use crate::domain::data::{self, nome_do_dia};
use crate::domain::dinheiro::Dinheiro;
use crate::domain::financeiro::Fluxo;
use crate::domain::percentual::Percentual;

const ALTURA: f32 = 250.0;
/// O egui_plot esmaece marcas próximas; um passo grande mantém o texto legível.
const MARCA_FORTE: f64 = 1000.0;

/// Cores conferidas quanto a contraste e daltonismo nos dois temas.
struct Paleta {
    fatias: [Color32; 5],
    outras: Color32,
    /// Do quase nada ao máximo, para o mapa de calor.
    calor: (Color32, Color32),
}

const fn cor(rgb: u32) -> Color32 {
    let [_, r, g, b] = rgb.to_be_bytes();
    Color32::from_rgb(r, g, b)
}

const CLARA: Paleta = Paleta {
    fatias: [cor(0x257DE0), cor(0xF47230), cor(0x00B894), cor(0xF2A600), cor(0xEE7FAC)],
    outras: cor(0x8A8580),
    calor: (cor(0xCCE3FD), cor(0x0E3D7E)),
};

const ESCURA: Paleta = Paleta {
    fatias: [cor(0x338CED), cor(0xE76624), cor(0x00A888), cor(0xD28E05), cor(0xE24D8B)],
    outras: cor(0x8A8580),
    calor: (cor(0x24405F), cor(0xB6D5F8)),
};

fn paleta(ui: &Ui) -> &'static Paleta {
    if ui.visuals().dark_mode { &ESCURA } else { &CLARA }
}

fn cor_entradas(ui: &Ui) -> Color32 {
    paleta(ui).fatias[0]
}

fn cor_saidas(ui: &Ui) -> Color32 {
    paleta(ui).fatias[1]
}

fn cor_da_grade(ui: &Ui) -> Color32 {
    ui.visuals().widgets.noninteractive.bg_stroke.color.gamma_multiply(0.7)
}

fn em_reais(valor: Dinheiro) -> f64 {
    valor.centavos() as f64 / 100.0
}

/// "R$ 1,5 mil", para o eixo não ocupar espaço demais.
fn no_eixo(valor: f64) -> String {
    let absoluto = valor.abs();
    let curto = |v: f64| format!("{v:.1}").trim_end_matches(".0").replace('.', ",");
    if absoluto >= 1_000_000.0 {
        format!("R$ {} mi", curto(valor / 1_000_000.0))
    } else if absoluto >= 1_000.0 {
        format!("R$ {} mil", curto(valor / 1_000.0))
    } else {
        format!("R$ {valor:.0}")
    }
}

/// O que os dois gráficos de entradas e saídas têm em comum. Sem zoom nem
/// arrasto, que só confundiriam e roubariam a rolagem da página.
fn base<'a>(id: &str, fluxos: &'a [Fluxo], nome: impl Fn(&Fluxo) -> String + Clone + 'a) -> Plot<'a> {
    let detalhe = nome.clone();
    let em = |x: f64| {
        let indice = x.round();
        (indice >= 0.0 && (x - indice).abs() < 0.5).then_some(indice as usize)
    };
    Plot::new(id)
        .height(ALTURA)
        .allow_drag(false)
        .allow_zoom(false)
        .allow_scroll(false)
        .allow_boxed_zoom(false)
        .allow_axis_zoom_drag(false)
        .allow_double_click_reset(false)
        .show_background(false)
        .show_y(false)
        .show_grid([false, true])
        .include_y(0.0)
        .y_axis_formatter(|marca, _| no_eixo(marca.value))
        .label_formatter(move |posicao| {
            let x = match posicao {
                HoverPosition::NearDataPoint { position, .. } | HoverPosition::Elsewhere { position } => {
                    position.x
                }
            };
            let f = fluxos.get(em(x)?)?;
            Some(format!(
                "{}\nEntrou: {}\nSaiu: {}\nResultado: {}",
                detalhe(f),
                f.receitas,
                f.despesas,
                f.resultado()
            ))
        })
        .x_axis_formatter(move |marca, _| {
            // Marcas entre dois pontos não têm data.
            let indice = em(marca.value).filter(|i| (marca.value - *i as f64).abs() < 0.01);
            indice.and_then(|i| fluxos.get(i)).map(&nome).unwrap_or_default()
        })
}

/// Legenda acima do gráfico, onde nunca cobre os dados.
fn legenda(ui: &mut Ui, series: [(&str, Color32); 2]) {
    ui.horizontal(|ui| {
        for (nome, cor) in series {
            let (marca, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
            ui.painter().rect_filled(marca, 3.0, cor);
            ui.label(nome);
            ui.add_space(10.0);
        }
    });
}

fn marcas(quantas: usize, passo: usize) -> Vec<GridMark> {
    (0..quantas).step_by(passo.max(1)).map(|i| GridMark { value: i as f64, step_size: MARCA_FORTE }).collect()
}

/// Entradas e saídas de cada dia.
pub fn linhas_por_dia(ui: &mut Ui, dias: &[Fluxo]) {
    let (entradas, saidas) = (cor_entradas(ui), cor_saidas(ui));
    let pontos = |valor: fn(&Fluxo) -> Dinheiro| -> PlotPoints<'_> {
        dias.iter().enumerate().map(|(i, f)| [i as f64, em_reais(valor(f))]).collect()
    };
    let passo = dias.len().div_ceil(8);
    legenda(ui, [("Entradas", entradas), ("Saídas", saidas)]);
    let grade = cor_da_grade(ui);
    base("linhas_por_dia", dias, |f| f.inicio.format("%d/%m").to_string())
        .grid_color(grade)
        .x_grid_spacer(move |_| marcas(dias.len(), passo))
        .show(ui, |plot| {
            plot.line(Line::new("Entradas", pontos(|f| f.receitas)).color(entradas).width(2.0));
            plot.line(Line::new("Saídas", pontos(|f| f.despesas)).color(saidas).width(2.0));
        });
}

/// Receitas e despesas lado a lado em cada mês.
pub fn barras_por_mes(ui: &mut Ui, meses: &[Fluxo]) {
    let (entradas, saidas) = (cor_entradas(ui), cor_saidas(ui));
    let barras = |deslocamento: f64, cor: Color32, valor: fn(&Fluxo) -> Dinheiro| -> Vec<Bar> {
        meses
            .iter()
            .enumerate()
            .map(|(i, f)| {
                Bar::new(i as f64 + deslocamento, em_reais(valor(f)))
                    .width(0.34)
                    .fill(cor)
                    .stroke(Stroke::NONE)
            })
            .collect()
    };
    // As barras não têm balão próprio: o do gráfico já mostra o mês inteiro.
    legenda(ui, [("Receitas", entradas), ("Despesas", saidas)]);
    let grade = cor_da_grade(ui);
    base("barras_por_mes", meses, |f| data::mes_abreviado(f.inicio))
        .grid_color(grade)
        .x_grid_spacer(move |_| marcas(meses.len(), 1))
        .show(ui, |plot| {
            plot.bar_chart(
                BarChart::new("Receitas", barras(-0.19, entradas, |f| f.receitas))
                    .color(entradas)
                    .allow_hover(false),
            );
            plot.bar_chart(
                BarChart::new("Despesas", barras(0.19, saidas, |f| f.despesas))
                    .color(saidas)
                    .allow_hover(false),
            );
        });
}

/// Fatias com nome, valor e percentual ao lado. Da sexta categoria em diante, somam-se em "Outras".
pub fn pizza(ui: &mut Ui, fatias: &[(String, Dinheiro)]) {
    let total: Dinheiro = fatias.iter().map(|(_, v)| *v).sum();
    if total <= Dinheiro::ZERO {
        ui.weak("Nada neste mês ainda.");
        return;
    }
    let p = paleta(ui);
    let visiveis = if fatias.len() > p.fatias.len() + 1 { p.fatias.len() } else { fatias.len() };
    let mut partes: Vec<(String, Dinheiro, Color32)> = fatias[..visiveis]
        .iter()
        .enumerate()
        .map(|(i, (nome, valor))| (nome.clone(), *valor, p.fatias.get(i).copied().unwrap_or(p.outras)))
        .collect();
    let resto: Dinheiro = fatias[visiveis..].iter().map(|(_, v)| *v).sum();
    if resto > Dinheiro::ZERO {
        partes.push((format!("Outras ({})", fatias.len() - visiveis), resto, p.outras));
    }

    ui.horizontal(|ui| {
        let lado = 170.0;
        let (area, resposta) = ui.allocate_exact_size(vec2(lado, lado), Sense::hover());
        let fundo = ui.visuals().faint_bg_color;
        let raio = lado / 2.0 - 2.0;
        let no_angulo = |angulo: f32| area.center() + raio * vec2(angulo.sin(), -angulo.cos());
        let apontado = resposta.hover_pos().map(|pos| pos - area.center()).filter(|v| v.length() <= raio);
        let angulo_apontado = apontado.map(|v| v.x.atan2(-v.y).rem_euclid(TAU));
        let mut inicio = 0.0_f32;
        let mut dica = None;
        for (nome, valor, cor) in &partes {
            let abertura = (em_reais(*valor) / em_reais(total)) as f32 * TAU;
            let fim = inicio + abertura;
            // Uma malha só por fatia: triângulos soltos deixariam riscos entre si.
            let passos = (abertura / 0.03).ceil().max(1.0) as u32;
            let mut malha = Mesh::default();
            malha.colored_vertex(area.center(), *cor);
            for i in 0..=passos {
                malha.colored_vertex(no_angulo(inicio + abertura * i as f32 / passos as f32), *cor);
            }
            for i in 1..=passos {
                malha.add_triangle(0, i, i + 1);
            }
            ui.painter().add(Shape::mesh(malha));
            if angulo_apontado.is_some_and(|a| (inicio..fim).contains(&a)) {
                dica = Some(format!("{nome}\n{valor}"));
            }
            inicio = fim;
        }
        if partes.len() > 1 {
            let mut angulo = 0.0_f32;
            for (_, valor, _) in &partes {
                ui.painter().line_segment([area.center(), no_angulo(angulo)], Stroke::new(2.0, fundo));
                angulo += (em_reais(*valor) / em_reais(total)) as f32 * TAU;
            }
        }
        // Suaviza a borda, que a malha deixa serrilhada.
        ui.painter().circle_stroke(area.center(), raio, Stroke::new(1.5, fundo));
        mostrar_dica(resposta, dica);
        ui.add_space(8.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            for (nome, valor, cor) in &partes {
                ui.horizontal(|ui| {
                    ui.spacing_mut().interact_size.y = 18.0;
                    let (marca, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                    ui.painter().rect_filled(marca, 3.0, *cor);
                    let parte = Percentual::razao(*valor, total).unwrap_or_default();
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.add(egui::Label::new(RichText::new(nome).size(14.0)).truncate());
                        ui.label(RichText::new(format!("{valor}  •  {parte}")).size(12.0).weak());
                    });
                });
            }
        });
    });
}

fn mostrar_dica(resposta: Response, dica: Option<String>) {
    if let Some(texto) = dica {
        resposta.on_hover_ui_at_pointer(|ui| {
            ui.label(texto);
        });
    }
}

/// Uma barra por linha: rótulo, barra e valor escrito.
pub fn barras_horizontais(ui: &mut Ui, linhas: &[(String, Dinheiro, String)]) {
    let maior = linhas.iter().map(|(_, v, _)| *v).max().unwrap_or_default();
    if maior <= Dinheiro::ZERO {
        ui.weak("Aparece depois das primeiras vendas.");
        return;
    }
    let cor = cor_entradas(ui);
    let texto = ui.visuals().text_color();
    let fonte = FontId::proportional(14.0);
    for (rotulo, valor, detalhe) in linhas {
        let (area, resposta) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
        let pintor = ui.painter();
        pintor.text(area.left_center(), Align2::LEFT_CENTER, rotulo, fonte.clone(), texto);
        pintor.text(area.right_center(), Align2::RIGHT_CENTER, valor.to_string(), fonte.clone(), texto);
        let trilho = Rect::from_min_max(
            pos2(area.left() + 110.0, area.center().y - 6.0),
            pos2((area.right() - 100.0).max(area.left() + 110.0), area.center().y + 6.0),
        );
        let proporcao = (em_reais(*valor) / em_reais(maior)).clamp(0.0, 1.0) as f32;
        let barra = Rect::from_min_size(trilho.min, vec2(trilho.width() * proporcao, trilho.height()));
        // Reta na base e arredondada na ponta.
        pintor.rect_filled(barra, egui::CornerRadius { nw: 0, sw: 0, ne: 4, se: 4 }, cor);
        mostrar_dica(resposta, (!detalhe.is_empty()).then(|| format!("{rotulo}\n{detalhe}")));
    }
}

/// Pedidos por dia da semana (linhas) e hora (colunas); mais forte é mais movimento.
pub fn mapa_de_calor(ui: &mut Ui, mapa: &MapaDeCalor) {
    let maximo = mapa.maximo();
    if maximo == 0 {
        ui.weak("Aparece depois das primeiras vendas.");
        return;
    }
    const ROTULO: f32 = 110.0;
    const CELULA: f32 = 28.0;
    let (fraca, forte) = paleta(ui).calor;
    let vazia = ui.visuals().widgets.noninteractive.bg_stroke.color.gamma_multiply(0.35);
    let texto = ui.visuals().text_color();
    let colunas = mapa.horas.len() as f32;
    let largura = ((ui.available_width() - ROTULO) / colunas).clamp(18.0, 120.0);
    let tamanho = vec2(ROTULO + largura * colunas, CELULA * 7.0 + 20.0);
    let (area, resposta) = ui.allocate_exact_size(tamanho, Sense::hover());
    let pintor = ui.painter();
    let fonte = FontId::proportional(13.0);
    let mut dica = None;
    let celula = |linha: usize, coluna: usize| {
        let canto: Pos2 = area.min + vec2(ROTULO + largura * coluna as f32, 20.0 + CELULA * linha as f32);
        Rect::from_min_size(canto, vec2(largura, CELULA))
    };
    for (coluna, hora) in mapa.horas.iter().enumerate() {
        let topo = celula(0, coluna).center_top() - vec2(0.0, 11.0);
        pintor.text(topo, Align2::CENTER_CENTER, format!("{hora}h"), fonte.clone(), texto);
    }
    for (linha, (dia, valores)) in SEMANA.into_iter().zip(&mapa.pedidos).enumerate() {
        let esquerda = pos2(area.left(), celula(linha, 0).center().y);
        pintor.text(esquerda, Align2::LEFT_CENTER, nome_do_dia(dia), fonte.clone(), texto);
        for (coluna, &pedidos) in valores.iter().enumerate() {
            let quadro = celula(linha, coluna);
            let cor =
                if pedidos == 0 { vazia } else { fraca.lerp_to_gamma(forte, pedidos as f32 / maximo as f32) };
            pintor.rect_filled(quadro.shrink(1.0), 3.0, cor);
            if resposta.hover_pos().is_some_and(|p| quadro.contains(p)) {
                pintor.rect_stroke(quadro.shrink(1.0), 3.0, Stroke::new(1.5, texto), StrokeKind::Inside);
                let hora = mapa.horas[coluna];
                let quantos = if pedidos == 1 { "1 pedido".to_owned() } else { format!("{pedidos} pedidos") };
                dica = Some(format!("{}, {hora}h às {}h\n{quantos}", nome_do_dia(dia), (hora + 1) % 24));
            }
        }
    }
    mostrar_dica(resposta, dica);
    ui.horizontal(|ui| {
        ui.weak("Menos pedidos");
        for i in 0..5 {
            let (quadro, _) = ui.allocate_exact_size(vec2(18.0, 12.0), Sense::hover());
            ui.painter().rect_filled(quadro, 2.0, fraca.lerp_to_gamma(forte, i as f32 / 4.0));
        }
        ui.weak(format!("Mais pedidos (até {maximo})"));
    });
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn eixo_abreviado() {
        for (valor, esperado) in [
            (0.0, "R$ 0"),
            (250.0, "R$ 250"),
            (1500.0, "R$ 1,5 mil"),
            (20_000.0, "R$ 20 mil"),
            (2e6, "R$ 2 mi"),
        ] {
            assert_eq!(no_eixo(valor), esperado);
        }
    }
}
