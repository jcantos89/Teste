use eframe::egui::{self, Id, Key, KeyboardShortcut, Modal, Modifiers, RichText, ScrollArea, Ui};

use super::botao;

/// O que o usuário fez em um formulário neste quadro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Acao {
    Nada,
    Salvar,
    Fechar,
}

const SALVAR: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);

fn janela(ctx: &egui::Context, id: impl std::hash::Hash + std::fmt::Debug) -> Modal {
    Modal::new(Id::unique(id)).frame(egui::Frame::popup(&ctx.global_style()).inner_margin(20))
}

/// Formulário sobre a tela. Clicar fora não fecha, para não perder o que foi digitado.
/// Mostrado depois de outro com título diferente, fica por cima dele, que continua como estava.
pub fn formulario(
    ctx: &egui::Context,
    titulo: &str,
    largura: f32,
    rotulo_salvar: &str,
    conteudo: impl FnOnce(&mut Ui),
) -> Acao {
    let altura = ctx.content_rect().height();
    let resposta = janela(ctx, ("formulario", titulo)).show(ctx, |ui| {
        ui.set_width(largura);
        ui.label(RichText::new(titulo).size(20.0).strong());
        ui.add_space(6.0);
        ScrollArea::vertical().max_height((altura - 170.0).max(200.0)).show(ui, |ui| {
            // Espaço para a barra de rolagem não cobrir os campos.
            ui.set_width(largura - 12.0);
            conteudo(ui);
        });
        ui.add_space(10.0);
        let mut acao = Acao::Nada;
        ui.horizontal(|ui| {
            if botao::principal(ui, rotulo_salvar).on_hover_text("Ctrl+S").clicked() {
                acao = Acao::Salvar;
            }
            if ui.button("Cancelar").on_hover_text("Esc").clicked() {
                acao = Acao::Fechar;
            }
        });
        acao
    });
    if resposta.inner != Acao::Nada || !resposta.is_top_modal {
        return resposta.inner;
    }
    if ctx.input_mut(|i| i.consume_shortcut(&SALVAR)) {
        Acao::Salvar
    } else if !resposta.any_popup_open && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        Acao::Fechar
    } else {
        Acao::Nada
    }
}

/// Janela só de consulta; devolve verdadeiro quando deve fechar.
pub fn consulta(ctx: &egui::Context, titulo: &str, largura: f32, conteudo: impl FnOnce(&mut Ui)) -> bool {
    let altura = ctx.content_rect().height();
    let resposta = janela(ctx, "consulta").show(ctx, |ui| {
        ui.set_width(largura);
        ui.label(RichText::new(titulo).size(20.0).strong());
        ui.add_space(6.0);
        ScrollArea::vertical().max_height((altura - 170.0).max(200.0)).show(ui, conteudo);
        ui.add_space(10.0);
        ui.button("Fechar").clicked()
    });
    resposta.inner || resposta.should_close()
}

/// Pergunta antes de uma ação que não dá para desfazer com facilidade.
/// `Some(true)` confirma, `Some(false)` desiste, `None` ainda aguarda.
pub fn confirmar(ctx: &egui::Context, titulo: &str, mensagem: &str, rotulo: &str) -> Option<bool> {
    let resposta = janela(ctx, "confirmacao").show(ctx, |ui| {
        ui.set_width(380.0);
        ui.label(RichText::new(titulo).size(18.0).strong());
        ui.label(mensagem);
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if botao::perigo(ui, rotulo).clicked() {
                Some(true)
            } else if ui.button("Voltar").clicked() {
                Some(false)
            } else {
                None
            }
        })
        .inner
    });
    resposta.inner.or_else(|| resposta.should_close().then_some(false))
}
