use eframe::egui::Ui;

use crate::domain::configuracao::Tema;
use crate::ui::componentes::cartao::cartao;
use crate::ui::telas::Contexto;
use crate::ui::tema;

pub fn mostrar(ui: &mut Ui, c: &mut Contexto<'_>) {
    cartao(ui, "Aparência", |ui| {
        let mut escolhido = *c.tema;
        ui.horizontal(|ui| {
            for &opcao in Tema::TODOS {
                ui.selectable_value(&mut escolhido, opcao, opcao.rotulo());
            }
        });
        if escolhido != *c.tema {
            match c.app.salvar_tema(escolhido) {
                Ok(()) => {
                    *c.tema = escolhido;
                    tema::aplicar(ui.ctx(), escolhido);
                    c.avisos.sucesso("Tema salvo.");
                }
                Err(erro) => c.avisos.erro(&erro),
            }
        }
    });

    cartao(ui, "Banco de dados", |ui| {
        ui.label("Todos os seus dados ficam neste arquivo, neste computador:");
        ui.monospace(c.app.caminho_banco().display().to_string());
        if ui.button("Copiar caminho").clicked() {
            ui.ctx().copy_text(c.app.caminho_banco().display().to_string());
            c.avisos.sucesso("Caminho copiado.");
        }
        ui.weak(format!("Versão da estrutura: {}", c.app.versao_banco()));
    });
}
