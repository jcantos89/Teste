use eframe::egui::{self, Color32, RichText, ScrollArea};

use super::componentes::avisos::Avisos;
use super::telas::{Contexto, Secao, Telas};
use super::tema;
use crate::application::Aplicacao;
use crate::domain::configuracao::Tema;
use crate::erro::Resultado;

pub struct App {
    pub(super) aplicacao: Aplicacao,
    avisos: Avisos,
    tema: Tema,
    telas: Telas,
    nome_estabelecimento: String,
    secao: Secao,
}

impl App {
    pub fn novo(ctx: &egui::Context, aplicacao: Aplicacao) -> Resultado<Self> {
        let tema = aplicacao.tema()?;
        tema::instalar(ctx);
        tema::aplicar(ctx, tema);
        Ok(Self {
            nome_estabelecimento: aplicacao.nome_estabelecimento()?,
            aplicacao,
            avisos: Avisos::default(),
            tema,
            telas: Telas::default(),
            secao: Secao::Dashboard,
        })
    }

    fn menu(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        ui.label(RichText::new(&self.nome_estabelecimento).size(18.0).strong().color(Color32::WHITE));
        ui.label(RichText::new("Pizzaria Gestor").small().color(tema::MENU_TEXTO));
        ui.add_space(10.0);
        ScrollArea::vertical().show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            for &secao in Secao::TODAS {
                let ativa = secao == self.secao;
                let cor = if ativa { Color32::WHITE } else { tema::MENU_TEXTO };
                let botao = egui::Button::new((
                    RichText::new(secao.icone()).size(17.0).color(cor),
                    RichText::new(secao.titulo()).size(15.0).color(cor),
                ))
                .right_text("") // empurra ícone e título para a esquerda
                .fill(if ativa { tema::DESTAQUE } else { Color32::TRANSPARENT })
                .stroke(egui::Stroke::NONE)
                .min_size(egui::vec2(ui.available_width(), 34.0));
                if ui.add(botao).clicked() {
                    self.secao = secao;
                    // Outra tela pode ter mudado os dados que esta mostra.
                    self.telas.recarregar();
                }
            }
        });
    }
}

impl App {
    pub(super) fn desenhar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("menu")
            .exact_size(210.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(tema::MENU_FUNDO).inner_margin(12))
            .show(ui, |ui| self.menu(ui));

        let fundo = ui.visuals().panel_fill;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(fundo).inner_margin(24)).show(ui, |ui| {
            ui.heading(self.secao.titulo());
            ui.add_space(10.0);
            let mut contexto = Contexto {
                app: &mut self.aplicacao,
                avisos: &mut self.avisos,
                tema: &mut self.tema,
                nome_estabelecimento: &mut self.nome_estabelecimento,
            };
            self.telas.mostrar(self.secao, ui, &mut contexto);
        });

        self.avisos.mostrar(ui.ctx());
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.desenhar(ui);
    }
}
