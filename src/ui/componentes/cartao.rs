use eframe::egui::{self, Frame, RichText, Stroke, Ui};

/// Bloco com fundo e borda que agrupa informações relacionadas.
pub fn cartao(ui: &mut Ui, titulo: &str, conteudo: impl FnOnce(&mut Ui)) {
    let visual = ui.visuals();
    Frame::new()
        .fill(visual.faint_bg_color)
        .stroke(Stroke::new(1.0, visual.widgets.noninteractive.bg_stroke.color))
        .corner_radius(10)
        .inner_margin(egui::Margin::same(18))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(titulo).size(17.0).strong());
            ui.add_space(4.0);
            conteudo(ui);
        });
    ui.add_space(8.0);
}

/// Número em destaque, com uma explicação curta embaixo.
pub fn indicador(ui: &mut Ui, titulo: &str, valor: &str, detalhe: &str) {
    let visual = ui.visuals();
    Frame::new()
        .fill(visual.faint_bg_color)
        .stroke(Stroke::new(1.0, visual.widgets.noninteractive.bg_stroke.color))
        .corner_radius(10)
        .inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.label(RichText::new(titulo).size(13.0));
            ui.label(RichText::new(valor).size(21.0).strong());
            ui.add(egui::Label::new(RichText::new(detalhe).size(12.0).weak()).truncate());
        });
}
