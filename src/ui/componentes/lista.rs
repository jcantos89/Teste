use eframe::egui::{self, Key, KeyboardShortcut, Modifiers, RichText, TextEdit, Ui};
use egui_extras::{Column, TableBuilder, TableRow};
use egui_phosphor::regular as icones;

use super::botao;
use crate::ui::tema;

const NOVO: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::N);
const BUSCAR: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::F);

/// Botão "novo", com Ctrl+N. O atalho não vale com uma janela aberta.
pub fn botao_novo(ui: &mut Ui, rotulo: &str) -> bool {
    let clicou =
        botao::principal(ui, &format!("{} {rotulo}", icones::PLUS)).on_hover_text("Ctrl+N").clicked();
    let livre = ui.ctx().memory(|m| m.top_modal_layer().is_none());
    clicou || (livre && ui.input_mut(|i| i.consume_shortcut(&NOVO)))
}

pub fn busca(ui: &mut Ui, texto: &mut String, dica: &str) {
    let resposta = ui.add(TextEdit::singleline(texto).hint_text(dica).desired_width(260.0));
    if pediu_busca(ui) {
        resposta.request_focus();
    }
}

/// Ctrl+F, quando não há janela aberta.
pub fn pediu_busca(ui: &mut Ui) -> bool {
    let livre = ui.ctx().memory(|m| m.top_modal_layer().is_none());
    livre && ui.input_mut(|i| i.consume_shortcut(&BUSCAR))
}

/// Abas simples no topo da tela.
pub fn abas<T: Copy + PartialEq>(ui: &mut Ui, atual: &mut T, opcoes: &[(T, &str)]) {
    ui.horizontal(|ui| {
        for (valor, rotulo) in opcoes {
            ui.selectable_value(atual, *valor, *rotulo);
        }
    });
    ui.add_space(6.0);
}

/// Tabela que ocupa o resto da tela e só desenha as linhas visíveis.
/// Sem linhas, mostra `vazio` com a orientação do que fazer.
pub fn tabela(
    ui: &mut Ui,
    id: &str,
    colunas: &[(&str, Column)],
    linhas: usize,
    vazio: &str,
    mut linha: impl FnMut(&mut TableRow<'_, '_>, usize),
) {
    if linhas == 0 {
        ui.add_space(30.0);
        ui.vertical_centered(|ui| ui.label(RichText::new(vazio).color(ui.visuals().weak_text_color())));
        return;
    }
    let mut construtor = TableBuilder::new(ui)
        .id_salt(id)
        .striped(true)
        .auto_shrink(false)
        .cell_layout(egui::Layout::left_to_right(egui::Align::Center));
    for (_, coluna) in colunas {
        construtor = construtor.column(*coluna);
    }
    construtor
        .header(30.0, |mut topo| {
            for (titulo, _) in colunas {
                topo.col(|ui| {
                    ui.strong(*titulo);
                });
            }
        })
        .body(|corpo| {
            corpo.rows(36.0, linhas, |mut r| {
                let indice = r.index();
                linha(&mut r, indice);
            });
        });
}

/// Célula de texto que corta o excesso e mostra tudo ao passar o mouse.
pub fn texto(linha: &mut TableRow<'_, '_>, conteudo: impl Into<String>) {
    linha.col(|ui| {
        ui.add(egui::Label::new(conteudo.into()).truncate());
    });
}

/// Selo de cliente fiel; com presente quando está na hora do brinde.
pub fn selo_fiel(ui: &mut Ui, merece_brinde: bool, resumo: &str) {
    let texto = if merece_brinde {
        format!("{} Brinde", icones::GIFT)
    } else {
        format!("{} Fiel", icones::SEAL_CHECK)
    };
    ui.label(RichText::new(texto).size(13.0).strong().color(tema::texto_sucesso(ui))).on_hover_text(resumo);
}

/// Etiqueta colorida curta, como "Estoque baixo".
pub fn etiqueta(ui: &mut Ui, conteudo: &str, alerta: bool) {
    let cor = if alerta { tema::texto_erro(ui) } else { tema::texto_sucesso(ui) };
    ui.label(RichText::new(conteudo).size(13.0).strong().color(cor));
}
