use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Area, Color32, Frame, Id, Order, RichText};

use crate::erro::{ErroApp, Resultado};
use crate::ui::tema;

const MAXIMO: usize = 3;

struct Aviso {
    texto: String,
    cor: Color32,
    expira: Instant,
}

/// Mensagens temporárias no canto da janela.
#[derive(Default)]
pub struct Avisos(Vec<Aviso>);

impl Avisos {
    pub fn sucesso(&mut self, texto: impl Into<String>) {
        self.adicionar(texto.into(), tema::SUCESSO, 3);
    }

    pub fn erro(&mut self, erro: &ErroApp) {
        self.adicionar(erro.to_string(), tema::ERRO, 8);
    }

    pub fn alerta(&mut self, texto: impl Into<String>) {
        self.adicionar(texto.into(), tema::ERRO, 5);
    }

    /// Mostra o erro, se houver, e devolve o valor em caso de sucesso.
    pub fn conferir<T>(&mut self, resultado: Resultado<T>) -> Option<T> {
        match resultado {
            Ok(valor) => Some(valor),
            Err(erro) => {
                self.erro(&erro);
                None
            }
        }
    }

    fn adicionar(&mut self, texto: String, cor: Color32, segundos: u64) {
        if self.0.len() >= MAXIMO {
            self.0.remove(0);
        }
        self.0.push(Aviso { texto, cor, expira: Instant::now() + Duration::from_secs(segundos) });
    }

    pub fn mostrar(&mut self, ctx: &egui::Context) {
        let agora = Instant::now();
        self.0.retain(|aviso| aviso.expira > agora);
        // Sem isto, o aviso só sumiria quando o usuário mexesse o mouse.
        if let Some(proximo) = self.0.iter().map(|a| a.expira).min() {
            ctx.request_repaint_after(proximo.saturating_duration_since(agora));
        }
        if self.0.is_empty() {
            return;
        }
        Area::new(Id::unique("avisos"))
            .order(Order::Tooltip)
            // O clique atravessa o aviso e chega ao que estiver embaixo.
            .interactable(false)
            // No topo, para não cobrir o botão de finalizar a venda.
            .anchor(Align2::RIGHT_TOP, [-20.0, 20.0])
            .show(ctx, |ui| {
                for aviso in &self.0 {
                    Frame::new().fill(aviso.cor).corner_radius(8).inner_margin(14).show(ui, |ui| {
                        ui.set_max_width(360.0);
                        ui.label(RichText::new(&aviso.texto).color(Color32::WHITE));
                    });
                }
            });
    }
}
