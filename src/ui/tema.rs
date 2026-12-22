use eframe::egui::{self, Color32, CornerRadius, FontId, Stroke, TextStyle, Theme, Visuals};

use crate::domain::configuracao::Tema;

pub const DESTAQUE: Color32 = Color32::from_rgb(0xC2, 0x41, 0x0C);
pub const MENU_FUNDO: Color32 = Color32::from_rgb(0x2B, 0x21, 0x1D);
pub const MENU_TEXTO: Color32 = Color32::from_rgb(0xDC, 0xD0, 0xC8);
pub const SUCESSO: Color32 = Color32::from_rgb(0x15, 0x80, 0x3D);
pub const ERRO: Color32 = Color32::from_rgb(0xB9, 0x1C, 0x1C);

/// Vermelho legível sobre o fundo do tema em uso.
pub fn texto_erro(ui: &egui::Ui) -> Color32 {
    if ui.visuals().dark_mode { Color32::from_rgb(0xFC, 0xA5, 0xA5) } else { ERRO }
}

pub fn texto_sucesso(ui: &egui::Ui) -> Color32 {
    if ui.visuals().dark_mode { Color32::from_rgb(0x86, 0xEF, 0xAC) } else { SUCESSO }
}

/// Define fontes, espaços e cores dos dois temas; basta chamar uma vez.
pub fn instalar(ctx: &egui::Context) {
    // Ícones embutidos: a aparência não depende das fontes de cada Windows.
    let mut fontes = egui::FontDefinitions::default();
    egui_phosphor::add_to_fonts(&mut fontes, egui_phosphor::Variant::Regular);
    ctx.set_fonts(fontes);

    ctx.all_styles_mut(|estilo| {
        for (tipo, tamanho) in [
            (TextStyle::Heading, 26.0),
            (TextStyle::Body, 15.0),
            (TextStyle::Button, 15.0),
            (TextStyle::Small, 12.0),
        ] {
            estilo.text_styles.insert(tipo, FontId::proportional(tamanho));
        }
        estilo.spacing.item_spacing = egui::vec2(10.0, 8.0);
        estilo.spacing.button_padding = egui::vec2(12.0, 7.0);
        estilo.spacing.interact_size.y = 32.0;
    });

    let mut claro = Visuals::light();
    claro.panel_fill = Color32::from_rgb(0xFA, 0xF7, 0xF4);
    claro.window_fill = Color32::WHITE;
    claro.faint_bg_color = Color32::WHITE;
    claro.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(0x29, 0x25, 0x24);
    ctx.set_visuals_of(Theme::Light, completar(claro));

    let mut escuro = Visuals::dark();
    escuro.panel_fill = Color32::from_rgb(0x1C, 0x19, 0x17);
    escuro.window_fill = Color32::from_rgb(0x29, 0x25, 0x24);
    escuro.faint_bg_color = Color32::from_rgb(0x29, 0x25, 0x24);
    escuro.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(0xE7, 0xE5, 0xE4);
    ctx.set_visuals_of(Theme::Dark, completar(escuro));
}

fn completar(mut visual: Visuals) -> Visuals {
    visual.selection.bg_fill = DESTAQUE;
    visual.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    let cantos = CornerRadius::same(8);
    // Sem contorno, campos e caixas de seleção quase somem no fundo claro.
    let contorno =
        if visual.dark_mode { Color32::from_gray(0x5C) } else { Color32::from_rgb(0xB8, 0xAE, 0xA6) };
    visual.widgets.inactive.bg_stroke = Stroke::new(1.0, contorno);
    let estados = &mut visual.widgets;
    for estado in [
        &mut estados.noninteractive,
        &mut estados.inactive,
        &mut estados.hovered,
        &mut estados.active,
        &mut estados.open,
    ] {
        estado.corner_radius = cantos;
    }
    visual
}

pub fn aplicar(ctx: &egui::Context, tema: Tema) {
    ctx.set_theme(match tema {
        Tema::Claro => Theme::Light,
        Tema::Escuro => Theme::Dark,
    });
}
