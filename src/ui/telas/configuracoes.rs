use eframe::egui::{ScrollArea, Ui};

use crate::domain::configuracao::Tema;
use crate::domain::venda::RegraMeioAMeio;
use crate::ui::componentes::botao;
use crate::ui::componentes::campo::Campo;
use crate::ui::componentes::cartao::cartao;
use crate::ui::telas::Contexto;
use crate::ui::tema;

#[derive(Default)]
pub struct Tela {
    estabelecimento: Option<(Campo, Campo)>,
}

impl Tela {
    pub fn recarregar(&mut self) {
        self.estabelecimento = None;
    }

    pub fn mostrar(&mut self, ui: &mut Ui, c: &mut Contexto<'_>) {
        ScrollArea::vertical().show(ui, |ui| {
            self.mostrar_estabelecimento(ui, c);
            mostrar_preferencias(ui, c);
        });
    }

    fn mostrar_estabelecimento(&mut self, ui: &mut Ui, c: &mut Contexto<'_>) {
        if self.estabelecimento.is_none() {
            let cnpj = c.app.cnpj();
            let cnpj = c.avisos.conferir(cnpj).unwrap_or_default();
            self.estabelecimento = Some((Campo::novo(c.nome_estabelecimento.as_str()), Campo::novo(cnpj)));
        }
        let Some((nome, cnpj)) = &mut self.estabelecimento else { return };
        let mut salvar = false;
        cartao(ui, "Estabelecimento", |ui| {
            ui.columns(2, |col| {
                nome.mostrar(&mut col[0], "Nome do estabelecimento *");
                cnpj.mostrar(&mut col[1], "CNPJ (opcional)");
            });
            salvar = botao::principal(ui, "Salvar dados").clicked();
            ui.weak("O regime tributário e as alíquotas ficam na tela Impostos.");
        });
        let Some(novo) = salvar.then(|| nome.ler_obrigatorio()).flatten() else { return };
        let resultado = c.app.salvar_estabelecimento(&novo, &cnpj.texto);
        if c.avisos.conferir(resultado).is_some() {
            *c.nome_estabelecimento = novo;
            c.avisos.sucesso("Dados do estabelecimento salvos.");
            self.recarregar();
        }
    }
}

fn mostrar_preferencias(ui: &mut Ui, c: &mut Contexto<'_>) {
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
