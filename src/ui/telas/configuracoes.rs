use eframe::egui::Ui;

use crate::domain::configuracao::Tema;
use crate::domain::venda::RegraMeioAMeio;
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

    cartao(ui, "Pizza meio a meio", |ui| {
        let lida = c.app.regra_meio_a_meio();
        let Some(atual) = c.avisos.conferir(lida) else { return };
        let mut escolhida = atual;
        ui.label("Quanto cobrar por uma pizza com mais de um sabor:");
        ui.horizontal(|ui| {
            for &opcao in RegraMeioAMeio::TODOS {
                ui.radio_value(&mut escolhida, opcao, opcao.rotulo());
            }
        });
        if escolhida != atual {
            let resultado = c.app.salvar_regra_meio_a_meio(escolhida);
            if c.avisos.conferir(resultado).is_some() {
                c.avisos.sucesso("Regra salva.");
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
