//! Interface em egui. Só apresenta dados e chama a camada `application`.

mod app;
mod componentes;
mod telas;
mod tema;
#[cfg(test)]
mod testes;

use anyhow::anyhow;
use eframe::egui;

use crate::application::Aplicacao;

pub fn executar(aplicacao: Aplicacao) -> anyhow::Result<()> {
    let opcoes = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id("pizzaria-gestor")
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([820.0, 560.0]),
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        "Pizzaria Gestor",
        opcoes,
        Box::new(|cc| Ok(Box::new(app::App::novo(&cc.egui_ctx, aplicacao)?))),
    )
    .map_err(|erro| anyhow!("{erro}"))
}
