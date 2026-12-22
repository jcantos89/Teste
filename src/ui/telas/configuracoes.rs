use eframe::egui::Ui;

use crate::domain::configuracao::Tema;
use crate::ui::app::App;
use crate::ui::componentes::cartao::cartao;
use crate::ui::tema;

pub fn mostrar(app: &mut App, ui: &mut Ui) {
    cartao(ui, "Aparência", |ui| {
        let mut escolhido = app.tema;
        ui.horizontal(|ui| {
            for &opcao in Tema::TODOS {
                ui.selectable_value(&mut escolhido, opcao, opcao.rotulo());
            }
        });
        if escolhido != app.tema {
            match app.aplicacao.salvar_tema(escolhido) {
                Ok(()) => {
                    app.tema = escolhido;
                    tema::aplicar(ui.ctx(), escolhido);
                    app.avisos.sucesso("Tema salvo.");
                }
                Err(erro) => app.avisos.erro(&erro),
            }
        }
    });

    cartao(ui, "Banco de dados", |ui| {
        ui.label("Todos os seus dados ficam neste arquivo, neste computador:");
        ui.monospace(app.aplicacao.caminho_banco().display().to_string());
        if ui.button("Copiar caminho").clicked() {
            ui.ctx().copy_text(app.aplicacao.caminho_banco().display().to_string());
            app.avisos.sucesso("Caminho copiado.");
        }
        ui.weak(format!("Versão da estrutura: {}", app.aplicacao.versao_banco()));
    });
}
