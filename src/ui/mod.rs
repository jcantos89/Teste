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

/// Uma pizza vista de cima, desenhada ponto a ponto.
fn icone() -> egui::IconData {
    const LADO: u8 = 64;
    const FATIAS_DE_CALABRESA: [(f32, f32); 5] =
        [(23.0, 22.0), (41.0, 20.0), (45.0, 38.0), (30.0, 34.0), (24.0, 46.0)];
    let mut rgba = Vec::with_capacity(usize::from(LADO) * usize::from(LADO) * 4);
    for y in 0..LADO {
        for x in 0..LADO {
            let distancia = |cx: f32, cy: f32| (f32::from(x) + 0.5 - cx).hypot(f32::from(y) + 0.5 - cy);
            let do_centro = distancia(32.0, 32.0);
            rgba.extend_from_slice(&if do_centro > 31.0 {
                [0, 0, 0, 0]
            } else if do_centro > 26.0 {
                [0xB4, 0x6A, 0x2C, 0xFF]
            } else if FATIAS_DE_CALABRESA.iter().any(|&(cx, cy)| distancia(cx, cy) < 5.5) {
                [0xB9, 0x1C, 0x1C, 0xFF]
            } else {
                [0xF6, 0xC1, 0x4B, 0xFF]
            });
        }
    }
    egui::IconData { rgba, width: LADO.into(), height: LADO.into() }
}

pub fn executar(aplicacao: Aplicacao) -> anyhow::Result<()> {
    let opcoes = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id("pizzaria-gestor")
            .with_icon(icone())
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
