use chrono::{Days, NaiveDate};
use eframe::egui::{Align, Layout, Ui, vec2};
use egui_phosphor::regular as icones;

use super::botao;
use super::campo::Campo;
use crate::domain::data;

/// Escolha de um intervalo de datas, com atalhos para os mais comuns.
pub struct Periodo {
    de: Campo,
    ate: Campo,
    valor: (NaiveDate, NaiveDate),
}

impl Periodo {
    pub fn novo(de: NaiveDate, ate: NaiveDate) -> Self {
        Self { de: Campo::data(de), ate: Campo::data(ate), valor: (de, ate) }
    }

    pub fn datas(&self) -> (NaiveDate, NaiveDate) {
        self.valor
    }

    /// Verdadeiro quando o período mudou.
    pub fn mostrar(&mut self, ui: &mut Ui, hoje: NaiveDate) -> bool {
        let antes = self.valor;
        let dias_atras = |dias| hoje.checked_sub_days(Days::new(dias)).unwrap_or(hoje);
        let linha = vec2(ui.available_width(), 54.0);
        ui.allocate_ui_with_layout(linha, Layout::left_to_right(Align::Max), |ui| {
            for (rotulo, de, ate) in [
                ("Hoje", hoje, hoje),
                ("Ontem", dias_atras(1), dias_atras(1)),
                ("7 dias", dias_atras(6), hoje),
                ("Este mês", data::primeiro_dia_do_mes(hoje), hoje),
            ] {
                if ui.selectable_label(self.valor == (de, ate), rotulo).clicked() {
                    *self = Self::novo(de, ate);
                }
            }
            for (campo, rotulo) in [(&mut self.de, "De"), (&mut self.ate, "Até")] {
                ui.allocate_ui(vec2(110.0, 54.0), |ui| campo.mostrar_data(ui, rotulo));
            }
            // Datas pela metade ficam sem efeito até o usuário terminar.
            if let (Ok(de), Ok(ate)) = (data::ler(&self.de.texto), data::ler(&self.ate.texto))
                && self.ate.texto.len() == 10
                && self.de.texto.len() == 10
            {
                if de <= ate {
                    self.valor = (de, ate);
                } else {
                    ui.weak("A data inicial é depois da final.");
                }
            }
        });
        ui.add_space(4.0);
        self.valor != antes
    }
}

/// Navegação de mês em mês; verdadeiro quando mudou.
pub fn navegar_mes(ui: &mut Ui, mes: &mut NaiveDate) -> bool {
    let antes = *mes;
    if botao::icone(ui, icones::CARET_LEFT, "Mês anterior") {
        *mes = data::somar_meses(*mes, -1, 1);
    }
    ui.strong(data::mes_por_extenso(*mes));
    if botao::icone(ui, icones::CARET_RIGHT, "Próximo mês") {
        *mes = data::somar_meses(*mes, 1, 1);
    }
    *mes != antes
}
