use std::path::PathBuf;

use chrono::NaiveDate;
use eframe::egui::{ScrollArea, Ui};

use crate::application::Aplicacao;
use crate::domain::configuracao::Tema;
use crate::domain::data;
use crate::domain::fidelidade::RegraFidelidade;
use crate::domain::venda::RegraMeioAMeio;
use crate::erro::Resultado;
use crate::ui::componentes::botao;
use crate::ui::componentes::campo::Campo;
use crate::ui::componentes::cartao::cartao;
use crate::ui::componentes::janela;
use crate::ui::telas::Contexto;
use crate::ui::telas::impressao::{Opcoes, imprimir};
use crate::ui::telas::transferencia::{Transferencia, dados_trocados};
use crate::ui::tema;

#[derive(Default)]
pub struct Tela {
    estabelecimento: Option<(Campo, Campo)>,
    backup: Option<Backup>,
    /// Arquivo escolhido, à espera da confirmação.
    restaurar: Option<PathBuf>,
    fidelidade: Option<(Campo, Campo, Campo)>,
    confirmar_cardapio: bool,
    transferencia: Transferencia,
    comanda: Opcoes,
}

struct Backup {
    ligado: bool,
    pasta: PathBuf,
    existentes: Vec<NaiveDate>,
}

impl Backup {
    fn carregar(app: &Aplicacao) -> Resultado<Self> {
        Ok(Self {
            ligado: app.backup_automatico_ligado()?,
            pasta: app.pasta_dos_backups()?,
            existentes: app.backups_automaticos()?,
        })
    }
}

impl Tela {
    pub fn recarregar(&mut self) {
        self.estabelecimento = None;
        self.backup = None;
        self.fidelidade = None;
        self.comanda.recarregar();
    }

    pub fn mostrar(&mut self, ui: &mut Ui, c: &mut Contexto<'_>) {
        ScrollArea::vertical().show(ui, |ui| {
            self.mostrar_estabelecimento(ui, c);
            cartao(ui, "Comanda da cozinha", |ui| {
                ui.label("Sai na impressora térmica a cada venda finalizada. Na entrega, traz o endereço em letra grande.");
                let opcoes = self.comanda.mostrar(ui, c);
                let pronta = opcoes.is_some_and(|o| o.impressora.is_some());
                ui.add_enabled_ui(pronta, |ui| {
                    if ui.button("Imprimir teste").clicked() {
                        let teste = c.app.comanda_de_teste();
                        if c.avisos.conferir(teste).is_some_and(|t| imprimir(c, &t)) {
                            c.avisos.sucesso("Teste enviado para a impressora.");
                        }
                    }
                });
            });
            self.mostrar_backup(ui, c);
            cartao(ui, "Levar os dados para outro computador", |ui| {
                ui.label(
                    "Exportar grava tudo em um único arquivo: vendas, produtos, clientes, estoque, finanças e \
                     configurações. No outro computador, use Importar.",
                );
                self.transferencia.botoes(ui, c);
            });
            self.mostrar_fidelidade(ui, c);
            self.mostrar_cardapio(ui);
            mostrar_preferencias(ui, c);
        });
        self.confirmar_restauracao(ui, c);
        self.transferencia.confirmar(ui, c);
        self.carregar_cardapio(ui, c);
    }

    fn mostrar_backup(&mut self, ui: &mut Ui, c: &mut Contexto<'_>) {
        cartao(ui, "Backup", |ui| {
            ui.horizontal(|ui| {
                if botao::principal(ui, "Fazer backup agora").clicked()
                    && let Some(pasta) = escolher_pasta("Onde salvar o backup")
                {
                    let resultado = c.app.fazer_backup(&pasta);
                    if let Some(arquivo) = c.avisos.conferir(resultado) {
                        c.avisos.sucesso(format!("Backup salvo em {}", arquivo.display()));
                    }
                }
                if ui.button("Restaurar um backup").clicked() {
                    self.restaurar = rfd::FileDialog::new()
                        .set_title("Escolha o backup")
                        .add_filter("Backup do Pizzaria Gestor", &["db"])
                        .pick_file();
                }
            });
            ui.add_space(8.0);

            if self.backup.is_none() {
                let lido = Backup::carregar(c.app);
                self.backup = c.avisos.conferir(lido);
            }
            // Uma pasta que não abre não pode impedir de escolher outra.
            let Backup { mut ligado, pasta, existentes } = self.backup.take().unwrap_or_else(|| Backup {
                ligado: true,
                pasta: PathBuf::new(),
                existentes: Vec::new(),
            });
            let mut mudou = false;
            if ui.checkbox(&mut ligado, "Fazer backup automático todos os dias").changed() {
                let resultado = c.app.ligar_backup_automatico(ligado);
                c.avisos.conferir(resultado);
                mudou = true;
            }
            if ligado {
                ui.weak("Um arquivo por dia, atualizado ao fechar o programa. Ficam guardados os 7 últimos.");
                ui.monospace(pasta.display().to_string());
                ui.horizontal(|ui| {
                    let nova = if ui.button("Mudar a pasta").clicked() {
                        escolher_pasta("Pasta dos backups automáticos").map(Some)
                    } else if ui.button("Usar a pasta padrão").clicked() {
                        Some(None)
                    } else {
                        None
                    };
                    if let Some(nova) = nova {
                        let resultado = c.app.escolher_pasta_dos_backups(nova.as_deref());
                        if c.avisos.conferir(resultado).is_some() {
                            c.avisos.sucesso("Pasta dos backups salva.");
                        }
                        mudou = true;
                    }
                });
                ui.label(match existentes.first() {
                    Some(dia) => format!("Último backup automático: {}.", data::escrever(*dia)),
                    None => "Nenhum backup automático nesta pasta ainda.".to_owned(),
                });
                ui.weak("Guarde também uma cópia em um pendrive: se o computador quebrar, os backups dele vão junto.");
            }
            if mudou {
                let resultado = c.app.backup_do_dia();
                c.avisos.conferir(resultado);
            } else {
                self.backup = Some(Backup { ligado, pasta, existentes });
            }
        });
    }

    fn mostrar_fidelidade(&mut self, ui: &mut Ui, c: &mut Contexto<'_>) {
        if self.fidelidade.is_none() {
            let lida = c.app.regra_de_fidelidade();
            let Some(r) = c.avisos.conferir(lida) else { return };
            self.fidelidade = Some((
                Campo::novo(r.pedidos.to_string()),
                Campo::novo(r.dias.to_string()),
                Campo::novo(r.brinde),
            ));
        }
        let Some((pedidos, dias, brinde)) = &mut self.fidelidade else { return };
        let mut salvar = false;
        cartao(ui, "Clientes fiéis", |ui| {
            ui.label(
                "Quem atinge esta regra ganha um selo no cadastro e na venda, com o lembrete do brinde.",
            );
            ui.columns(3, |col| {
                pedidos.mostrar(&mut col[0], "Pedidos para ser fiel *");
                dias.mostrar(&mut col[1], "Nos últimos quantos dias *");
                brinde.mostrar(&mut col[2], "Brinde sugerido");
            });
            ui.weak("Depois de um brinde, o próximo é lembrado quando o cliente fizer de novo esse número de pedidos.");
            salvar = botao::principal(ui, "Salvar regra").clicked();
        });
        if !salvar {
            return;
        }
        let numero = |t: &str| t.trim().parse::<u32>().map_err(|_| "Digite um número inteiro, como 5.");
        let (Some(pedidos), Some(dias)) = (pedidos.ler(numero), dias.ler(numero)) else { return };
        let regra = RegraFidelidade { pedidos, dias, brinde: brinde.texto.clone() };
        let resultado = c.app.salvar_regra_de_fidelidade(&regra);
        if c.avisos.conferir(resultado).is_some() {
            c.avisos.sucesso("Regra de fidelidade salva.");
        }
    }

    fn mostrar_cardapio(&mut self, ui: &mut Ui) {
        cartao(ui, "Cardápio dos panfletos", |ui| {
            ui.label(
                "Cadastra as pizzas, esfihas e bebidas dos seus panfletos com os ingredientes de cada uma, \
                 sem preço nem estoque. O que já existe não muda.",
            );
            self.confirmar_cardapio |= ui.button("Carregar cardápio").clicked();
        });
    }

    fn carregar_cardapio(&mut self, ui: &Ui, c: &mut Contexto<'_>) {
        if !self.confirmar_cardapio {
            return;
        }
        let mensagem = "Serão criados mais de 130 produtos e seus ingredientes. Se quiser poder voltar atrás, faça um backup antes.";
        let Some(sim) = janela::confirmar(ui.ctx(), "Carregar o cardápio?", mensagem, "Carregar") else {
            return;
        };
        self.confirmar_cardapio = false;
        if !sim {
            return;
        }
        let resultado = c.app.carregar_cardapio_do_panfleto();
        if let Some(novos) = c.avisos.conferir(resultado) {
            c.avisos.sucesso(format!(
                "Cardápio carregado: {} produtos e {} insumos novos. Defina os preços em Produtos.",
                novos.produtos, novos.insumos
            ));
        }
    }

    fn confirmar_restauracao(&mut self, ui: &Ui, c: &mut Contexto<'_>) {
        let Some(arquivo) = &self.restaurar else { return };
        let mensagem = format!(
            "Todos os dados atuais serão trocados pelos deste arquivo:\n\n{}\n\nAntes da troca, os dados de agora são guardados na pasta de backups deste computador.",
            arquivo.display()
        );
        let Some(sim) = janela::confirmar(ui.ctx(), "Restaurar backup?", &mensagem, "Restaurar") else {
            return;
        };
        let arquivo = self.restaurar.take().filter(|_| sim);
        let Some(arquivo) = arquivo else { return };
        let resultado = c.app.restaurar_backup(&arquivo);
        if c.avisos.conferir(resultado).is_none() {
            return;
        }
        dados_trocados(ui, c);
        c.avisos.sucesso("Backup restaurado.");
    }

    #[cfg(test)]
    pub fn pedir_restauracao(&mut self, arquivo: PathBuf) {
        self.restaurar = Some(arquivo);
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

fn escolher_pasta(titulo: &str) -> Option<PathBuf> {
    rfd::FileDialog::new().set_title(titulo).pick_folder()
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
