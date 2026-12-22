use std::collections::HashMap;

use eframe::egui::{ComboBox, Ui};
use egui_extras::Column;
use egui_phosphor::regular as icones;

use super::formularios::{Desfecho, concluir};
use super::{Contexto, excluir_cadastro};
use crate::application::cadastros::{Cadastro, Lista};
use crate::domain::cliente::{Cliente, Tag};
use crate::domain::data;
use crate::domain::fidelidade::RegraFidelidade;
use crate::domain::texto::combina;
use crate::domain::venda::{HistoricoCliente, Venda};
use crate::domain::{Id, NOVO};
use crate::ui::componentes::campo::Campo;
use crate::ui::componentes::janela::{Acao, confirmar, consulta, formulario};
use crate::ui::componentes::{botao, lista};

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Ordem {
    #[default]
    Nome,
    Pedidos,
    Gasto,
    Ticket,
}

impl Ordem {
    const TODAS: &'static [Self] = &[Self::Nome, Self::Pedidos, Self::Gasto, Self::Ticket];

    fn rotulo(self) -> &'static str {
        match self {
            Self::Nome => "Nome",
            Self::Pedidos => "Mais pedidos",
            Self::Gasto => "Maior gasto",
            Self::Ticket => "Maior ticket médio",
        }
    }
}

#[derive(Default)]
pub struct Tela {
    dados: Option<Dados>,
    busca: String,
    inativos: bool,
    so_fieis: bool,
    ordem: Ordem,
    formulario: Option<Formulario>,
    excluir: Option<(Id, String)>,
    pedidos: Option<(Cliente, Vec<Venda>)>,
}

#[derive(Default)]
struct Dados {
    clientes: Vec<Cliente>,
    historico: HashMap<Id, HistoricoCliente>,
    regra: RegraFidelidade,
}

#[derive(Default)]
pub(super) struct Formulario {
    id: Id,
    nome: Campo,
    telefone: Campo,
    endereco: Campo,
    bairro: Campo,
    aniversario: Campo,
    observacoes: Campo,
    fiel: bool,
    /// Selo de fidelidade já conquistado, para mostrar no cadastro.
    selo: Option<(bool, String)>,
    tags: Vec<Tag>,
    /// Lidas ao abrir e depois de criar uma tag.
    todas: Option<Vec<Tag>>,
    nova_tag: Option<Campo>,
}

impl Formulario {
    fn de(c: &Cliente, selo: Option<(bool, String)>) -> Self {
        Self {
            id: c.id,
            nome: Campo::novo(&c.nome),
            telefone: Campo::novo(&c.telefone),
            endereco: Campo::novo(&c.endereco),
            bairro: Campo::novo(&c.bairro),
            aniversario: Campo::novo(c.aniversario.map(data::escrever_aniversario).unwrap_or_default()),
            observacoes: Campo::novo(&c.observacoes),
            fiel: c.fiel,
            selo,
            tags: c.tags.clone(),
            ..Self::default()
        }
    }

    pub(super) fn mostrar(&mut self, ui: &mut Ui, c: &mut Contexto<'_>) -> Desfecho {
        if self.todas.is_none() {
            let lidas = c.app.itens_da_lista(Lista::Tag);
            let lidas = c.avisos.conferir(lidas).unwrap_or_default();
            self.todas = Some(lidas.into_iter().map(|(id, nome)| Tag { id, nome }).collect());
        }
        let titulo = if self.id == NOVO { "Novo cliente" } else { "Editar cliente" };
        let mut criar = None;
        let acao = formulario(ui.ctx(), titulo, 520.0, "Salvar", |ui| criar = self.campos(ui));
        if let Some(nome) = criar {
            let resultado = c.app.criar_item_da_lista(Lista::Tag, &nome);
            if let Some(id) = c.avisos.conferir(resultado) {
                if !self.tags.iter().any(|t| t.id == id) {
                    self.tags.push(Tag { id, nome });
                }
                self.todas = None;
            }
        }
        match acao {
            Acao::Nada => Desfecho::Aberta,
            Acao::Fechar => Desfecho::Desistiu,
            Acao::Salvar => {
                let Some(cliente) = self.ler() else { return Desfecho::Aberta };
                let resultado = c.app.salvar_cliente(&cliente);
                let Some(id) = c.avisos.conferir(resultado) else { return Desfecho::Aberta };
                c.avisos.sucesso("Cliente salvo.");
                Desfecho::Salvo(id)
            }
        }
    }

    /// Devolve o nome da tag que o usuário pediu para criar.
    fn campos(&mut self, ui: &mut Ui) -> Option<String> {
        if let Some((merece, resumo)) = &self.selo {
            ui.horizontal(|ui| {
                lista::selo_fiel(ui, *merece, resumo);
                ui.weak(resumo);
            });
        }
        self.nome.mostrar(ui, "Nome *");
        ui.columns(2, |col| {
            self.telefone.mostrar(&mut col[0], "Telefone");
            self.aniversario.mostrar_data(&mut col[1], "Aniversário (o ano é opcional)");
        });
        ui.columns(2, |col| {
            self.endereco.mostrar(&mut col[0], "Endereço");
            self.bairro.mostrar(&mut col[1], "Bairro");
        });
        ui.horizontal_wrapped(|ui| {
            for tag in self.todas.iter().flatten() {
                let mut marcada = self.tags.iter().any(|t| t.id == tag.id);
                if ui.checkbox(&mut marcada, &tag.nome).changed() {
                    if marcada {
                        self.tags.push(tag.clone());
                    } else {
                        self.tags.retain(|t| t.id != tag.id);
                    }
                }
            }
            if self.nova_tag.is_none() && ui.small_button(format!("{} Criar tag", icones::PLUS)).clicked() {
                self.nova_tag = Some(Campo::default());
            }
        });
        let mut criar = None;
        if let Some(campo) = &mut self.nova_tag {
            let mut fechar = false;
            ui.columns(2, |col| {
                campo.mostrar(&mut col[0], "Nome da tag");
                col[1].add_space(18.0);
                col[1].horizontal(|ui| {
                    if ui.button("Criar").clicked() {
                        criar = campo.ler_obrigatorio();
                    }
                    fechar = ui.button("Desistir").clicked();
                });
            });
            if criar.is_some() || fechar {
                self.nova_tag = None;
            }
        }
        ui.checkbox(&mut self.fiel, "Marcar como cliente fiel")
            .on_hover_text("Dá o selo mesmo antes de o cliente ter os pedidos da regra, em Configurações.");
        self.observacoes.mostrar_multilinha(ui, "Observações");
        criar
    }

    fn ler(&mut self) -> Option<Cliente> {
        let nome = self.nome.ler_obrigatorio();
        let aniversario = self.aniversario.ler_opcional(data::ler_aniversario);
        Some(Cliente {
            id: self.id,
            nome: nome?,
            aniversario: aniversario?,
            telefone: self.telefone.texto.clone(),
            endereco: self.endereco.texto.trim().to_owned(),
            bairro: self.bairro.texto.trim().to_owned(),
            observacoes: self.observacoes.texto.trim().to_owned(),
            ativo: true,
            fiel: self.fiel,
            tags: self.tags.clone(),
        })
    }
}

impl Tela {
    pub fn recarregar(&mut self) {
        self.dados = None;
    }

    pub fn mostrar(&mut self, ui: &mut Ui, c: &mut Contexto<'_>) {
        if self.dados.is_none() {
            let carregados = c.app.clientes().and_then(|clientes| {
                Ok(Dados {
                    clientes,
                    historico: c.app.historico_dos_clientes()?,
                    regra: c.app.regra_de_fidelidade()?,
                })
            });
            self.dados = Some(c.avisos.conferir(carregados).unwrap_or_default());
        }
        let Some(dados) = &self.dados else { return };

        ui.horizontal(|ui| {
            if lista::botao_novo(ui, "Novo cliente") {
                self.formulario = Some(Formulario::default());
            }
            lista::busca(ui, &mut self.busca, "Buscar por nome ou telefone");
            ui.checkbox(&mut self.so_fieis, "Só fiéis");
            ui.checkbox(&mut self.inativos, "Mostrar inativos");
            let titulo = ui.label("Ordenar por:");
            ComboBox::from_id_salt("ordem")
                .selected_text(self.ordem.rotulo())
                .show_ui(ui, |ui| {
                    for &ordem in Ordem::TODAS {
                        ui.selectable_value(&mut self.ordem, ordem, ordem.rotulo());
                    }
                })
                .response
                .labelled_by(titulo.id);
        });
        ui.add_space(6.0);

        let historico = |x: &Cliente| dados.historico.get(&x.id).copied().unwrap_or_default();
        let selo = |x: &Cliente| {
            let h = historico(x);
            let r = &dados.regra;
            r.fiel(x.fiel, &h).then(|| (r.merece_brinde(x.fiel, &h), r.resumo(&h)))
        };
        let mut visiveis: Vec<&Cliente> = dados
            .clientes
            .iter()
            .filter(|x| (x.ativo || self.inativos) && combina(&self.busca, &x.nome, &x.telefone))
            .filter(|x| !self.so_fieis || selo(x).is_some())
            .collect();
        match self.ordem {
            Ordem::Nome => {}
            Ordem::Pedidos => visiveis.sort_by_key(|x| std::cmp::Reverse(historico(x).pedidos)),
            Ordem::Gasto => visiveis.sort_by_key(|x| std::cmp::Reverse(historico(x).total)),
            Ordem::Ticket => visiveis.sort_by_key(|x| std::cmp::Reverse(historico(x).ticket_medio())),
        }
        let titulo_do_valor = match self.ordem {
            Ordem::Pedidos => "Pedidos",
            Ordem::Ticket => "Ticket médio",
            Ordem::Nome | Ordem::Gasto => "Total gasto",
        };
        let vazio = if dados.clientes.is_empty() {
            "Nenhum cliente ainda. Clique em \"Novo cliente\" para começar."
        } else {
            "Nenhum cliente encontrado."
        };
        let mut reativar = None;
        let mut ver = None;
        lista::tabela(
            ui,
            "clientes",
            &[
                ("Nome", Column::remainder().at_least(120.0).clip(true)),
                ("Fidelidade", Column::exact(80.0)),
                ("Telefone", Column::exact(120.0)),
                ("Bairro", Column::initial(90.0).clip(true)),
                ("Aniversário", Column::exact(85.0)),
                ("Tags", Column::initial(80.0).clip(true)),
                (titulo_do_valor, Column::exact(95.0)),
                ("", Column::exact(125.0)),
            ],
            visiveis.len(),
            vazio,
            |linha, i| {
                let x = visiveis[i];
                lista::texto(linha, &x.nome);
                linha.col(|ui| {
                    if let Some((merece, resumo)) = selo(x) {
                        lista::selo_fiel(ui, merece, &resumo);
                    }
                });
                lista::texto(linha, &x.telefone);
                lista::texto(linha, &x.bairro);
                lista::texto(linha, x.aniversario.map(data::escrever_aniversario).unwrap_or_default());
                let tags: Vec<&str> = x.tags.iter().map(|t| t.nome.as_str()).collect();
                lista::texto(linha, tags.join(", "));
                lista::texto(
                    linha,
                    match self.ordem {
                        Ordem::Pedidos => historico(x).pedidos.to_string(),
                        Ordem::Ticket => historico(x).ticket_medio().to_string(),
                        Ordem::Nome | Ordem::Gasto => historico(x).total.to_string(),
                    },
                );
                linha.col(|ui| {
                    if !x.ativo {
                        if ui.button("Reativar").clicked() {
                            reativar = Some(x.id);
                        }
                        return;
                    }
                    if botao::icone(ui, icones::CLOCK_COUNTER_CLOCKWISE, "Histórico de pedidos") {
                        ver = Some(x.clone());
                    }
                    if botao::icone(ui, icones::PENCIL_SIMPLE, "Editar") {
                        self.formulario = Some(Formulario::de(x, selo(x)));
                    }
                    if botao::icone(ui, icones::TRASH, "Excluir") {
                        self.excluir = Some((x.id, x.nome.clone()));
                    }
                });
            },
        );
        if let Some(id) = reativar {
            let resultado = c.app.reativar(Cadastro::Cliente, id);
            c.avisos.conferir(resultado);
            self.recarregar();
        }
        if let Some(cliente) = ver {
            let resultado = c.app.vendas_do_cliente(cliente.id);
            self.pedidos = c.avisos.conferir(resultado).map(|vendas| (cliente, vendas));
        }
        self.mostrar_pedidos(ui);
        self.mostrar_formulario(ui, c);
        self.confirmar_exclusao(ui, c);
    }

    fn mostrar_formulario(&mut self, ui: &mut Ui, c: &mut Contexto<'_>) {
        let Some(f) = &mut self.formulario else { return };
        let desfecho = f.mostrar(ui, c);
        if concluir(&mut self.formulario, desfecho).is_some() {
            self.recarregar();
        }
    }

    fn mostrar_pedidos(&mut self, ui: &mut Ui) {
        let Some((cliente, vendas)) = &self.pedidos else { return };
        let resumo =
            self.dados.as_ref().and_then(|d| d.historico.get(&cliente.id)).copied().unwrap_or_default();
        if consulta(ui.ctx(), &format!("Pedidos de {}", cliente.nome), 620.0, |ui| {
            if let Some(ultima) = resumo.ultima {
                ui.label(format!(
                    "Pedidos: {}  •  Total: {}  •  Ticket médio: {}  •  Último: {}",
                    resumo.pedidos,
                    resumo.total,
                    resumo.ticket_medio(),
                    data::escrever(ultima.date())
                ));
                ui.separator();
            }
            if vendas.is_empty() {
                ui.weak("Este cliente ainda não fez pedidos.");
            }
            for v in vendas {
                let valor = if v.cancelada() { "Cancelada".to_owned() } else { v.total.to_string() };
                ui.strong(format!("{}  •  {valor}", data::escrever(v.data_hora.date())));
                ui.label(v.itens_em_texto());
            }
        }) {
            self.pedidos = None;
        }
    }

    fn confirmar_exclusao(&mut self, ui: &mut Ui, c: &mut Contexto<'_>) {
        let Some((id, nome)) = &self.excluir else { return };
        let Some(sim) = confirmar(
            ui.ctx(),
            "Excluir cliente?",
            &format!("\"{nome}\" sairá da lista de clientes."),
            "Excluir",
        ) else {
            return;
        };
        if sim {
            excluir_cadastro(c, Cadastro::Cliente, *id);
            self.recarregar();
        }
        self.excluir = None;
    }
}
