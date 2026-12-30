//! Comanda da cozinha: escolha da impressora, prévia e impressão.

use eframe::egui::{Color32, Frame, RichText, Ui};

use super::Contexto;
use crate::application::comandas::OpcoesDeComanda;
use crate::domain::Id;
use crate::domain::comanda::{Comanda, Letra, Papel};
use crate::ui::componentes::botao;
use crate::ui::componentes::janela::consulta;
use crate::ui::componentes::seletor::seletor;

/// Opções deste computador, usadas nas Configurações e na janela da comanda.
#[derive(Default)]
pub struct Opcoes(Option<(OpcoesDeComanda, Vec<(String, String)>)>);

impl Opcoes {
    pub fn recarregar(&mut self) {
        self.0 = None;
    }

    /// Cada mudança é salva na hora. Devolve o que está valendo.
    pub fn mostrar(&mut self, ui: &mut Ui, c: &mut Contexto<'_>) -> Option<OpcoesDeComanda> {
        if self.0.is_none() {
            let lidas = c.app.opcoes_de_comanda().and_then(|o| Ok((o, c.app.impressoras()?)));
            let (opcoes, nomes) = c.avisos.conferir(lidas)?;
            self.0 = Some((opcoes, nomes.into_iter().map(|n| (n.clone(), n)).collect()));
        }
        let (opcoes, impressoras) = self.0.as_mut()?;
        let antes = opcoes.clone();
        if impressoras.is_empty() {
            ui.label(
                "Nenhuma impressora instalada neste computador. Instale a impressora térmica e volte aqui.",
            );
        }
        // Uma impressora desinstalada continua escolhida, mas não aparece na lista.
        let vazio = opcoes.impressora.clone().unwrap_or_else(|| "Escolha a impressora".to_owned());
        ui.columns(2, |col| {
            seletor(&mut col[0], "Impressora", "impressora", &mut opcoes.impressora, impressoras, &vazio);
            col[1].label(RichText::new("Largura do papel").size(13.0));
            col[1].horizontal(|ui| {
                for &papel in Papel::TODOS {
                    ui.radio_value(&mut opcoes.papel, papel, papel.rotulo());
                }
            });
        });
        ui.checkbox(&mut opcoes.automatica, "Imprimir a comanda ao finalizar cada venda");
        if *opcoes != antes {
            let resultado = c.app.salvar_opcoes_de_comanda(opcoes);
            c.avisos.conferir(resultado);
        }
        Some(opcoes.clone())
    }
}

/// Imprime sozinha se a impressora já foi escolhida; senão, abre a janela para escolhê-la.
pub fn ao_finalizar(c: &mut Contexto<'_>, venda: Id) -> Option<JanelaComanda> {
    let opcoes = c.app.opcoes_de_comanda();
    let opcoes = c.avisos.conferir(opcoes).filter(|o| o.automatica)?;
    if opcoes.impressora.is_none() {
        return JanelaComanda::nova(c, venda);
    }
    let comanda = c.app.comanda(venda);
    let comanda = c.avisos.conferir(comanda)?;
    if comanda.falta_endereco() {
        c.avisos.alerta("A comanda saiu sem endereço: escolha um cliente com endereço no cadastro.");
    }
    imprimir(c, &comanda);
    None
}

pub fn imprimir(c: &mut Contexto<'_>, comanda: &Comanda) -> bool {
    let resultado = c.app.imprimir(comanda);
    c.avisos.conferir(resultado).is_some()
}

pub struct JanelaComanda {
    comanda: Comanda,
    opcoes: Opcoes,
}

impl JanelaComanda {
    pub fn nova(c: &mut Contexto<'_>, venda: Id) -> Option<Self> {
        let comanda = c.app.comanda(venda);
        Some(Self { comanda: c.avisos.conferir(comanda)?, opcoes: Opcoes::default() })
    }

    /// Verdadeiro quando deve fechar.
    pub fn mostrar(&mut self, ui: &mut Ui, c: &mut Contexto<'_>) -> bool {
        let mut impressa = false;
        let titulo = format!("Comanda do pedido {}", self.comanda.numero);
        let fechar = consulta(ui.ctx(), &titulo, 480.0, |ui| {
            ui.set_width(468.0);
            let opcoes = self.opcoes.mostrar(ui, c);
            ui.add_space(4.0);
            let pronta = opcoes.as_ref().is_some_and(|o| o.impressora.is_some());
            ui.add_enabled_ui(pronta, |ui| {
                impressa = botao::principal(ui, "Imprimir comanda").clicked() && imprimir(c, &self.comanda);
            });
            ui.add_space(6.0);
            previa(ui, &self.comanda, opcoes.map_or(Papel::Mm80, |o| o.papel));
        });
        if impressa {
            c.avisos.sucesso("Comanda enviada para a impressora.");
        }
        fechar || impressa
    }
}

/// O papel como vai sair, em escala.
fn previa(ui: &mut Ui, comanda: &Comanda, papel: Papel) {
    const PONTOS_POR_MM: f32 = 5.0;
    // Na fonte de largura fixa do programa, cada letra ocupa 0,6 do tamanho.
    const LARGURA_DA_LETRA: f32 = 0.602;
    let largura = papel.largura_util() * PONTOS_POR_MM;
    Frame::new().fill(Color32::WHITE).inner_margin(14).show(ui, |ui| {
        ui.set_width(largura);
        ui.spacing_mut().item_spacing.y = 1.0;
        for linha in comanda.linhas(papel) {
            let tamanho = largura / linha.letra.colunas(papel) as f32 / LARGURA_DA_LETRA;
            let mut texto = RichText::new(linha.texto).monospace().size(tamanho).color(Color32::BLACK);
            if linha.negrito && linha.letra == Letra::Normal {
                texto = texto.strong();
            }
            ui.add(eframe::egui::Label::new(texto).extend());
        }
    });
}
