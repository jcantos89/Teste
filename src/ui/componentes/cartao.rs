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
