use eframe::egui::{Button, Color32, Response, RichText, Ui};

use crate::ui::tema;

/// Ação principal da tela ou do formulário.
pub fn principal(ui: &mut Ui, texto: &str) -> Response {
    ui.add(Button::new(RichText::new(texto).color(Color32::WHITE)).fill(tema::DESTAQUE))
}

pub fn perigo(ui: &mut Ui, texto: &str) -> Response {
    ui.add(Button::new(RichText::new(texto).color(Color32::WHITE)).fill(tema::ERRO))
}

/// Botão só com ícone; `dica` aparece ao passar o mouse e para leitores de tela.
pub fn icone(ui: &mut Ui, icone: &str, dica: &str) -> bool {
    let resposta = ui.add(Button::new(RichText::new(icone).size(17.0)).frame_when_inactive(false));
    resposta.widget_info(|| eframe::egui::WidgetInfo::labeled(eframe::egui::Role::Button, true, dica));
    resposta.on_hover_text(dica).clicked()
}
