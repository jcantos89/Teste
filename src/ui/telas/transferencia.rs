//! Exportar todos os dados para um arquivo e importá-los em outro computador.

use std::path::PathBuf;

use eframe::egui::Ui;
use egui_phosphor::regular as icones;

use super::Contexto;
use crate::domain::backup::ResumoDosDados;
use crate::ui::componentes::janela;
use crate::ui::tema;

/// Usado nas Configurações e na tela de início.
#[derive(Default)]
pub struct Transferencia {
    /// Arquivo escolhido e a comparação mostrada, à espera da confirmação.
    importar: Option<(PathBuf, String)>,
}

impl Transferencia {
    pub fn botoes(&mut self, ui: &mut Ui, c: &mut Contexto<'_>) {
        ui.horizontal(|ui| {
            if ui.button(format!("{} Exportar dados", icones::EXPORT)).clicked()
                && let Some(destino) = rfd::FileDialog::new()
                    .set_title("Onde salvar os dados")
                    .set_file_name(c.app.nome_para_exportar())
                    .add_filter(FILTRO, &["db"])
                    .save_file()
            {
                let resultado = c.app.exportar_dados(&destino);
                if let Some(arquivo) = c.avisos.conferir(resultado) {
                    c.avisos.sucesso(format!("Dados exportados para {}", arquivo.display()));
                }
            }
            if ui.button(format!("{} Importar dados", icones::DOWNLOAD_SIMPLE)).clicked()
                && let Some(arquivo) = rfd::FileDialog::new()
                    .set_title("Escolha o arquivo exportado")
                    .add_filter(FILTRO, &["db"])
                    .pick_file()
            {
                self.pedir_importacao(arquivo, c);
            }
        });
    }

    pub fn pedir_importacao(&mut self, arquivo: PathBuf, c: &mut Contexto<'_>) {
        let resumos = c.app.resumo_do_arquivo(&arquivo).and_then(|a| Ok((a, c.app.resumo_dos_dados()?)));
        self.importar =
            c.avisos.conferir(resumos).map(|(deles, daqui)| (arquivo, comparacao(&deles, &daqui)));
    }

    /// Deve ser chamada a cada quadro, depois dos botões.
    pub fn confirmar(&mut self, ui: &Ui, c: &mut Contexto<'_>) {
        let Some((_, mensagem)) = &self.importar else { return };
        let Some(sim) = janela::confirmar(ui.ctx(), "Importar estes dados?", mensagem, "Trocar os dados")
        else {
            return;
        };
        let Some((arquivo, _)) = self.importar.take().filter(|_| sim) else { return };
        let resultado = c.app.restaurar_backup(&arquivo);
        if c.avisos.conferir(resultado).is_some() {
            dados_trocados(ui, c);
            c.avisos.sucesso("Dados importados.");
        }
    }
}

const FILTRO: &str = "Dados do Pizzaria Gestor";

fn comparacao(deles: &ResumoDosDados, daqui: &ResumoDosDados) -> String {
    let mut texto = format!(
        "Os dados deste computador serão trocados pelos do arquivo. Os dois não são somados.\n\n\
         No arquivo\n{}\n\nNeste computador\n{}\n\n",
        deles.descricao(),
        daqui.descricao()
    );
    if daqui.ultima_venda > deles.ultima_venda {
        texto.push_str("Atenção: este computador tem vendas mais recentes que o arquivo. Elas sairão.\n\n");
    }
    texto.push_str("Antes da troca, os dados daqui são guardados na pasta de backups deste computador.");
    texto
}

/// Atualiza o que a janela guarda fora das telas depois de trocar o banco.
pub fn dados_trocados(ui: &Ui, c: &mut Contexto<'_>) {
    c.dados_trocados = true;
    let nome = c.app.nome_estabelecimento();
    if let Some(nome) = c.avisos.conferir(nome) {
        *c.nome_estabelecimento = nome;
    }
    let salvo = c.app.tema();
    if let Some(salvo) = c.avisos.conferir(salvo) {
        *c.tema = salvo;
        tema::aplicar(ui.ctx(), salvo);
    }
}
