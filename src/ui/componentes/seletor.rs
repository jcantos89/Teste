use eframe::egui::{ComboBox, Popup, PopupCloseBehavior, RichText, ScrollArea, TextEdit, Ui};
use egui_phosphor::regular as icones;

use super::botao;
use super::campo::Campo;
use crate::domain::Id;
use crate::domain::texto::normalizar;

/// Lista com busca. `None` no valor significa que nada foi escolhido.
pub fn seletor<T: Clone + PartialEq>(
    ui: &mut Ui,
    rotulo: &str,
    id: impl std::hash::Hash + std::fmt::Debug,
    valor: &mut Option<T>,
    opcoes: &[(T, String)],
    vazio: &str,
) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        let titulo = (!rotulo.is_empty()).then(|| ui.label(RichText::new(rotulo).size(13.0)));
        let escolhido = valor
            .as_ref()
            .and_then(|v| opcoes.iter().find(|(o, _)| o == v))
            .map_or(vazio, |(_, nome)| nome.as_str());
        let chave = ui.scope_id().with(("busca", &id));
        let largura = ui.available_width();
        let resposta = ComboBox::from_id_salt(&id)
            .width(largura)
            .truncate()
            .selected_text(escolhido.to_owned())
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .show_ui(ui, |ui| {
                let mut busca: String = ui.data_mut(|d| d.get_temp(chave)).unwrap_or_default();
                // Em listas curtas a busca só atrapalharia.
                if opcoes.len() > 8 {
                    let campo = ui.add(TextEdit::singleline(&mut busca).hint_text("Buscar…"));
                    if !campo.has_focus() && ui.memory(|m| m.focused().is_none()) {
                        campo.request_focus();
                    }
                }
                let procurado = normalizar(&busca);
                let mut fechar = false;
                ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                    for (opcao, nome) in opcoes.iter().filter(|(_, n)| normalizar(n).contains(&procurado)) {
                        if ui.selectable_label(valor.as_ref() == Some(opcao), nome).clicked() {
                            *valor = Some(opcao.clone());
                            fechar = true;
                        }
                    }
                });
                if fechar {
                    busca.clear();
                    Popup::close_all(ui.ctx());
                }
                ui.data_mut(|d| d.insert_temp(chave, busca));
            })
            .response;
        if let Some(titulo) = titulo {
            resposta.labelled_by(titulo.id);
        }
    });
}

/// Conteúdo com um botão de ícone à direita; verdadeiro quando ele é clicado.
pub fn com_botao(ui: &mut Ui, icone: &str, dica: &str, conteudo: impl FnOnce(&mut Ui)) -> bool {
    // Alinhado pelo topo, para o rótulo ficar na linha dos campos vizinhos.
    ui.horizontal_top(|ui| {
        let largura = ui.available_width() - 46.0;
        ui.allocate_ui(eframe::egui::vec2(largura, 0.0), conteudo);
        ui.vertical(|ui| {
            ui.add_space(16.0);
            botao::icone(ui, icone, dica)
        })
        .inner
    })
    .inner
}

/// Filtro de categoria para o topo das listas.
pub fn filtro_categoria<'a>(
    ui: &mut Ui,
    valor: &mut Option<Id>,
    categorias: impl Iterator<Item = (Id, &'a str)> + Clone,
) {
    const TODAS: &str = "Todas";
    let titulo = ui.label("Categoria:");
    let atual = categorias.clone().find(|(id, _)| Some(*id) == *valor).map_or(TODAS, |(_, nome)| nome);
    ComboBox::from_id_salt("filtro_categoria")
        .selected_text(atual.to_owned())
        .show_ui(ui, |ui| {
            ui.selectable_value(valor, None, TODAS);
            for (id, nome) in categorias {
                ui.selectable_value(valor, Some(id), nome);
            }
        })
        .response
        .labelled_by(titulo.id);
}

/// Seletor de categoria com um botão para criar outra ali mesmo.
#[derive(Debug, Default)]
pub struct SeletorComCriacao {
    novo: Option<Campo>,
}

impl SeletorComCriacao {
    /// Devolve o nome digitado quando o usuário pede para criar.
    pub fn mostrar(
        &mut self,
        ui: &mut Ui,
        rotulo: &str,
        valor: &mut Option<Id>,
        opcoes: &[(Id, String)],
    ) -> Option<String> {
        if let Some(campo) = &mut self.novo {
            campo.mostrar(ui, &format!("Nova: {}", rotulo.to_lowercase()));
            let mut criar = None;
            let mut fechar = false;
            ui.horizontal(|ui| {
                if ui.button("Criar").clicked() {
                    criar = campo.ler_obrigatorio();
                }
                fechar = ui.button("Desistir").clicked();
            });
            if criar.is_some() || fechar {
                self.novo = None;
            }
            return criar;
        }
        if com_botao(ui, icones::PLUS, "Criar outra categoria", |ui| {
            seletor(ui, rotulo, rotulo, valor, opcoes, "Escolha");
        }) {
            self.novo = Some(Campo::default());
        }
        None
    }
}
