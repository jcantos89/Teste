use std::fmt::Display;

use chrono::NaiveDate;
use eframe::egui::{Response, RichText, TextEdit, Ui};

use crate::domain::data;
use crate::domain::dinheiro::Dinheiro;
use crate::domain::percentual::Percentual;
use crate::ui::tema;

/// Texto em edição e o erro mostrado logo abaixo dele.
#[derive(Debug, Clone, Default)]
pub struct Campo {
    pub texto: String,
    erro: Option<String>,
}

impl Campo {
    pub fn novo(texto: impl Into<String>) -> Self {
        Self { texto: texto.into(), erro: None }
    }

    pub fn dinheiro(valor: Dinheiro) -> Self {
        Self::novo(so_numero(valor))
    }

    /// Vazio em vez de "0,00", para o usuário só digitar.
    pub fn dinheiro_ou_vazio(valor: Dinheiro) -> Self {
        if valor == Dinheiro::ZERO { Self::default() } else { Self::dinheiro(valor) }
    }

    pub fn percentual(valor: Percentual) -> Self {
        Self::novo(valor.to_string().trim_end_matches('%'))
    }

    pub fn data(valor: NaiveDate) -> Self {
        Self::novo(data::escrever(valor))
    }

    pub fn vazio(&self) -> bool {
        self.texto.trim().is_empty()
    }

    /// Converte o texto e guarda o erro, se houver, para aparecer no campo.
    pub fn ler<T, E: Display>(&mut self, converter: impl FnOnce(&str) -> Result<T, E>) -> Option<T> {
        match converter(&self.texto) {
            Ok(valor) => {
                self.erro = None;
                Some(valor)
            }
            Err(erro) => {
                self.erro = Some(erro.to_string());
                None
            }
        }
    }

    /// Como [`Self::ler`], mas o campo pode ficar em branco.
    pub fn ler_opcional<T, E: Display>(
        &mut self,
        converter: impl FnOnce(&str) -> Result<T, E>,
    ) -> Option<Option<T>> {
        if self.vazio() {
            self.erro = None;
            return Some(None);
        }
        self.ler(converter).map(Some)
    }

    pub fn ler_dinheiro(&mut self) -> Option<Dinheiro> {
        self.ler(str::parse)
    }

    /// Em branco vale zero.
    pub fn ler_dinheiro_ou_zero(&mut self) -> Option<Dinheiro> {
        self.ler_opcional(str::parse).map(Option::unwrap_or_default)
    }

    pub fn ler_obrigatorio(&mut self) -> Option<String> {
        self.ler(|texto| match texto.trim() {
            "" => Err("Preencha este campo."),
            preenchido => Ok(preenchido.to_owned()),
        })
    }

    pub fn mostrar(&mut self, ui: &mut Ui, rotulo: &str) -> Response {
        self.mostrar_com(ui, rotulo, |ui, texto| {
            ui.add(TextEdit::singleline(texto).desired_width(f32::INFINITY))
        })
    }

    pub fn mostrar_multilinha(&mut self, ui: &mut Ui, rotulo: &str) -> Response {
        self.mostrar_com(ui, rotulo, |ui, texto| {
            ui.add(TextEdit::multiline(texto).desired_rows(2).desired_width(f32::INFINITY))
        })
    }

    /// Ao sair do campo, "1234,5" vira "1.234,50".
    pub fn mostrar_dinheiro(&mut self, ui: &mut Ui, rotulo: &str) -> Response {
        let resposta = self.mostrar_com(ui, rotulo, |ui, texto| {
            ui.add(TextEdit::singleline(texto).hint_text("0,00").prefix("R$ ").desired_width(f32::INFINITY))
        });
        if resposta.lost_focus()
            && let Ok(valor) = self.texto.parse::<Dinheiro>()
        {
            self.texto = so_numero(valor);
        }
        resposta
    }

    pub fn mostrar_data(&mut self, ui: &mut Ui, rotulo: &str) -> Response {
        let resposta = self.mostrar_com(ui, rotulo, |ui, texto| {
            ui.add(TextEdit::singleline(texto).hint_text("dd/mm/aaaa").desired_width(f32::INFINITY))
        });
        if resposta.changed() {
            self.mascarar_data(ui, &resposta);
        }
        resposta
    }

    /// Só mexe quando se digita no fim, para não atrapalhar correções no meio.
    fn mascarar_data(&mut self, ui: &Ui, resposta: &Response) {
        let novo = data::mascarar(&self.texto);
        if novo == self.texto {
            return;
        }
        let Some(mut estado) = TextEdit::load_state(ui.ctx(), resposta.id) else { return };
        let fim = eframe::egui::text::CCursor::new(self.texto.chars().count());
        let no_fim = estado.cursor.char_range().is_none_or(|r| r.primary.index == fim.index);
        if no_fim {
            self.texto = novo;
            let fim = eframe::egui::text::CCursor::new(self.texto.chars().count());
            estado.cursor.set_char_range(Some(eframe::egui::text::CCursorRange::one(fim)));
            estado.store(ui.ctx(), resposta.id);
        }
    }

    fn mostrar_com(
        &mut self,
        ui: &mut Ui,
        rotulo: &str,
        editor: impl FnOnce(&mut Ui, &mut String) -> Response,
    ) -> Response {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            let titulo = ui.label(RichText::new(rotulo).size(13.0));
            let resposta = editor(ui, &mut self.texto).labelled_by(titulo.id);
            if resposta.changed() {
                self.erro = None;
            }
            if let Some(erro) = &self.erro {
                ui.label(RichText::new(erro).size(12.0).color(tema::texto_erro(ui)));
            }
            resposta
        })
        .inner
    }
}

fn so_numero(valor: Dinheiro) -> String {
    valor.to_string().replacen("R$ ", "", 1)
}
