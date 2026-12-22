use std::path::PathBuf;

use chrono::NaiveDate;
use eframe::egui::{ScrollArea, Ui};
use egui_phosphor::regular as icones;

use super::Contexto;
use crate::application::relatorios::Relatorio;
use crate::domain::data;
use crate::ui::componentes::cartao::cartao;
use crate::ui::componentes::periodo::{Periodo, navegar_mes};

#[derive(Default)]
pub struct Tela {
    periodo: Option<Periodo>,
    mes: Option<NaiveDate>,
}

fn escolher_arquivo(nome: &str, tipo: &str, extensao: &str) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title("Salvar relatório")
        .add_filter(tipo, &[extensao])
        .set_file_name(format!("{nome}.{extensao}"))
        .save_file()
        // No Linux, a janela devolve o nome sem a extensão se o usuário a apagar.
        .map(|caminho| if caminho.extension().is_some() { caminho } else { caminho.with_extension(extensao) })
}

impl Tela {
    pub fn mostrar(&mut self, ui: &mut Ui, c: &mut Contexto<'_>) {
        let hoje = c.app.hoje();
        ScrollArea::vertical().show(ui, |ui| {
            cartao(ui, "Relatório do mês em PDF", |ui| {
                let mes = self.mes.get_or_insert(data::primeiro_dia_do_mes(hoje));
                ui.label("Resultado, vendas, despesas e impostos estimados, pronto para imprimir.");
                ui.horizontal(|ui| {
                    navegar_mes(ui, mes);
                    if ui.button(format!("{} Salvar PDF", icones::FILE_PDF)).clicked()
                        && let Some(caminho) =
                            escolher_arquivo(&mes.format("relatorio-%Y-%m").to_string(), "PDF", "pdf")
                    {
                        let resultado = c.app.relatorio_do_mes(*mes, &caminho);
                        if c.avisos.conferir(resultado).is_some() {
                            c.avisos.sucesso(format!("PDF salvo em {}", caminho.display()));
                        }
                    }
                });
            });
            cartao(ui, "Planilhas para o Excel (CSV)", |ui| {
                let periodo =
                    self.periodo.get_or_insert_with(|| Periodo::novo(data::primeiro_dia_do_mes(hoje), hoje));
                ui.label("O período vale para vendas e despesas. Insumos e clientes saem como estão hoje.");
                periodo.mostrar(ui, hoje);
                let (de, ate) = periodo.datas();
                ui.horizontal(|ui| {
                    for &tipo in Relatorio::TODOS {
                        if !ui.button(format!("{} {}", icones::FILE_CSV, tipo.rotulo())).clicked() {
                            continue;
                        }
                        let nome = if tipo.usa_periodo() {
                            format!("{}-{de}-a-{ate}", tipo.codigo())
                        } else {
                            format!("{}-{hoje}", tipo.codigo())
                        };
                        let Some(caminho) = escolher_arquivo(&nome, "Planilha CSV", "csv") else { continue };
                        let resultado = c.app.exportar(tipo, de, ate, &caminho);
                        if let Some(linhas) = c.avisos.conferir(resultado) {
                            c.avisos.sucesso(format!("{linhas} linhas salvas em {}", caminho.display()));
                        }
                    }
                });
            });
        });
    }
}
