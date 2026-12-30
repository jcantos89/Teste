use std::time::Duration;

use chrono::NaiveDate;
use eframe::egui::text::LayoutJob;
use eframe::egui::{self, Align, Color32, FontId, Layout, RichText, ScrollArea, TextFormat, ViewportCommand};
use egui_phosphor::regular as icones;

use super::componentes::avisos::Avisos;
use super::telas::{Contexto, Secao, Telas, Transferencia};
use super::tema;
use crate::application::Aplicacao;
use crate::domain::configuracao::Tema;
use crate::erro::Resultado;

/// Como o programa está sendo usado. Escolhido a cada abertura.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Modo {
    /// Todas as telas, com o menu.
    Gestao,
    /// Só a tela de vendas, em tela cheia.
    PontoDeVenda,
}

pub struct App {
    pub(super) aplicacao: Aplicacao,
    avisos: Avisos,
    tema: Tema,
    pub(super) telas: Telas,
    nome_estabelecimento: String,
    /// `None` = na tela de início.
    modo: Option<Modo>,
    transferencia: Transferencia,
    secao: Secao,
    /// Último dia em que o backup automático foi tentado.
    dia_do_backup: Option<NaiveDate>,
}

impl App {
    pub fn novo(ctx: &egui::Context, aplicacao: Aplicacao) -> Resultado<Self> {
        let tema = aplicacao.tema()?;
        tema::instalar(ctx);
        tema::aplicar(ctx, tema);
        Ok(Self {
            nome_estabelecimento: aplicacao.nome_estabelecimento()?,
            aplicacao,
            avisos: Avisos::default(),
            tema,
            telas: Telas::default(),
            modo: None,
            transferencia: Transferencia::default(),
            secao: Secao::Dashboard,
            dia_do_backup: None,
        })
    }

    fn menu(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        ui.label(RichText::new(&self.nome_estabelecimento).size(18.0).strong().color(Color32::WHITE));
        let legenda = if self.aplicacao.demonstracao() { "Dados fictícios" } else { "Pizzaria Gestor" };
        ui.label(RichText::new(legenda).small().color(tema::MENU_TEXTO));
        ui.add_space(10.0);
        ScrollArea::vertical().show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            for &secao in Secao::TODAS {
                let ativa = secao == self.secao;
                let cor = if ativa { Color32::WHITE } else { tema::MENU_TEXTO };
                let botao = egui::Button::new((
                    RichText::new(secao.icone()).size(17.0).color(cor),
                    RichText::new(secao.titulo()).size(15.0).color(cor),
                ))
                .right_text("") // empurra ícone e título para a esquerda
                .fill(if ativa { tema::DESTAQUE } else { Color32::TRANSPARENT })
                .stroke(egui::Stroke::NONE)
                .min_size(egui::vec2(ui.available_width(), 34.0));
                if ui.add(botao).clicked() {
                    self.secao = secao;
                    // Outra tela pode ter mudado os dados que esta mostra.
                    self.telas.recarregar();
                }
            }
            ui.add_space(10.0);
            let voltar = RichText::new(format!("{} Trocar de modo", icones::ARROWS_LEFT_RIGHT))
                .size(13.0)
                .color(tema::MENU_TEXTO);
            if ui.add(egui::Button::new(voltar).frame(false)).clicked() {
                self.trocar_modo(ui.ctx(), None);
            }
        });
    }
}

impl App {
    /// Também cobre quem deixa o programa aberto de um dia para o outro.
    fn backup_do_dia(&mut self) {
        let hoje = self.aplicacao.hoje();
        if self.dia_do_backup != Some(hoje) {
            // Uma tentativa por dia: a pasta indisponível não vira um aviso a cada quadro.
            self.dia_do_backup = Some(hoje);
            let resultado = self.aplicacao.backup_do_dia();
            self.avisos.conferir(resultado);
        }
    }

    fn trocar_modo(&mut self, ctx: &egui::Context, modo: Option<Modo>) {
        let antes = self.modo;
        self.modo = modo;
        // O pedido em andamento continua; só os dados são lidos de novo.
        self.telas.recarregar();
        let cheia = |m| m == Some(Modo::PontoDeVenda);
        if cheia(antes) != cheia(modo) {
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(cheia(modo)));
        }
    }

    /// Dá às telas o que elas precisam e trata a troca dos dados.
    fn com_contexto(&mut self, usar: impl FnOnce(&mut Telas, &mut Transferencia, &mut Contexto<'_>)) {
        let mut contexto = Contexto {
            app: &mut self.aplicacao,
            avisos: &mut self.avisos,
            tema: &mut self.tema,
            nome_estabelecimento: &mut self.nome_estabelecimento,
            dados_trocados: false,
        };
        usar(&mut self.telas, &mut self.transferencia, &mut contexto);
        if contexto.dados_trocados {
            // Nada do que as telas guardam, nem um pedido pela metade, vale para os novos dados.
            self.telas = Telas::default();
        }
    }

    fn inicio(&mut self, ui: &mut egui::Ui) {
        let mut escolhido = None;
        egui::CentralPanel::default().show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space((ui.available_height() * 0.5 - 220.0).max(12.0));
                ui.heading(&self.nome_estabelecimento);
                if self.aplicacao.demonstracao() {
                    ui.weak("Dados fictícios");
                }
                ui.label("Como você quer usar o programa agora?");
                ui.add_space(18.0);
                let cartao = egui::vec2(300.0, 210.0);
                let largura = cartao.x * 2.0 + 20.0;
                ui.allocate_ui_with_layout(
                    egui::vec2(largura, cartao.y),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 20.0;
                        for (modo, icone, titulo, descricao) in [
                            (
                                Modo::Gestao,
                                icones::SQUARES_FOUR,
                                "Gestão total",
                                "Todas as telas: vendas, estoque, clientes, finanças e relatórios.",
                            ),
                            (
                                Modo::PontoDeVenda,
                                icones::STOREFRONT,
                                "Ponto de venda",
                                "Só as vendas, em tela cheia, para o balcão.",
                            ),
                        ] {
                            let texto = opcao(ui, icone, titulo, descricao);
                            if ui.add_sized(cartao, egui::Button::new(texto).wrap()).clicked() {
                                escolhido = Some(modo);
                            }
                        }
                    },
                );
                ui.add_space(26.0);
                ui.weak("Mudando de computador? Leve todos os dados em um arquivo.");
                self.com_contexto(|_, transferencia, c| {
                    ui.allocate_ui(egui::vec2(LARGURA_DA_TRANSFERENCIA, 0.0), |ui| {
                        transferencia.botoes(ui, c);
                    });
                    transferencia.confirmar(ui, c);
                });
            });
        });
        if escolhido.is_some() {
            self.trocar_modo(ui.ctx(), escolhido);
        }
    }

    fn gestao(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("menu")
            .exact_size(210.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(tema::MENU_FUNDO).inner_margin(12))
            .show(ui, |ui| self.menu(ui));

        let fundo = ui.visuals().panel_fill;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(fundo).inner_margin(24)).show(ui, |ui| {
            ui.heading(self.secao.titulo());
            ui.add_space(10.0);
            let secao = self.secao;
            self.com_contexto(|telas, _, c| telas.mostrar(secao, ui, c));
        });
    }

    fn ponto_de_venda(&mut self, ui: &mut egui::Ui) {
        let mut sair = false;
        egui::Panel::top("ponto_de_venda")
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(tema::MENU_FUNDO).inner_margin(egui::Margin::symmetric(24, 8)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let nome = RichText::new(&self.nome_estabelecimento).size(18.0).strong();
                    ui.label(nome.color(Color32::WHITE));
                    let legenda =
                        if self.aplicacao.demonstracao() { "Dados fictícios" } else { "Ponto de venda" };
                    ui.label(RichText::new(legenda).color(tema::MENU_TEXTO));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let texto = format!("{} Sair do ponto de venda", icones::SIGN_OUT);
                        sair = ui.button(texto).clicked();
                    });
                });
            });
        let fundo = ui.visuals().panel_fill;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(fundo).inner_margin(24)).show(ui, |ui| {
            self.com_contexto(|telas, _, c| telas.mostrar(Secao::Vendas, ui, c));
        });
        if sair {
            self.trocar_modo(ui.ctx(), None);
        }
    }

    pub(super) fn desenhar(&mut self, ui: &mut egui::Ui) {
        self.backup_do_dia();
        for resultado in self.aplicacao.impressoes_terminadas() {
            self.avisos.conferir(resultado);
        }
        if self.aplicacao.imprimindo() {
            // Para mostrar uma falha da impressora mesmo sem o usuário mexer no mouse.
            ui.ctx().request_repaint_after(Duration::from_millis(250));
        }
        match self.modo {
            None => self.inicio(ui),
            Some(Modo::Gestao) => self.gestao(ui),
            Some(Modo::PontoDeVenda) => self.ponto_de_venda(ui),
        }
        self.avisos.mostrar(ui.ctx());
    }
}

const LARGURA_DA_TRANSFERENCIA: f32 = 310.0;

/// Texto de uma opção da tela de início: ícone, título e explicação.
fn opcao(ui: &egui::Ui, icone: &str, titulo: &str, descricao: &str) -> LayoutJob {
    let cor = ui.visuals().text_color();
    let mut texto = LayoutJob { halign: Align::Center, ..LayoutJob::default() };
    for (trecho, tamanho, cor) in [(icone, 52.0, tema::DESTAQUE), (titulo, 21.0, cor), (descricao, 14.0, cor)]
    {
        if !texto.text.is_empty() {
            texto.append("\n", 0.0, TextFormat::simple(FontId::proportional(tamanho), cor));
        }
        texto.append(trecho, 0.0, TextFormat::simple(FontId::proportional(tamanho), cor));
    }
    texto
}

#[cfg(test)]
impl App {
    /// Como se o usuário tivesse escolhido `arquivo` na janela do sistema.
    pub(super) fn pedir_importacao(&mut self, arquivo: std::path::PathBuf) {
        self.com_contexto(|_, transferencia, c| transferencia.pedir_importacao(arquivo, c));
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.desenhar(ui);
    }

    fn on_exit(&mut self) {
        self.aplicacao.esperar_impressoes();
        // Sem janela para avisar; se falhou, a próxima abertura tenta de novo e mostra o motivo.
        if let Err(erro) = self.aplicacao.backup_ao_fechar() {
            eprintln!("{erro}");
        }
    }
}
