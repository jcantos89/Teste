use chrono::NaiveDate;
use eframe::egui::Ui;
use egui_extras::Column;
use egui_phosphor::regular as icones;

use super::Contexto;
use crate::application::cadastros::Lista;
use crate::domain::data;
use crate::domain::despesa::{Despesa, DespesaRecorrente, Frequencia};
use crate::domain::dinheiro::Dinheiro;
use crate::domain::texto::combina;
use crate::domain::{Id, NOVO};
use crate::erro::Resultado;
use crate::ui::componentes::campo::Campo;
use crate::ui::componentes::janela::{Acao, confirmar, formulario};
use crate::ui::componentes::seletor::SeletorComCriacao;
use crate::ui::componentes::{botao, lista};

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Aba {
    #[default]
    Lancamentos,
    Recorrentes,
}

#[derive(Default)]
pub struct Tela {
    dados: Option<Dados>,
    mes: Option<NaiveDate>,
    aba: Aba,
    busca: String,
    aberta: Option<Janela>,
}

#[derive(Default)]
struct Dados {
    despesas: Vec<Despesa>,
    recorrentes: Vec<DespesaRecorrente>,
    categorias: Vec<(Id, String)>,
}

enum Janela {
    Despesa(Formulario),
    Recorrente(DespesaRecorrente, Formulario),
    Excluir(Despesa),
    ExcluirRecorrente(DespesaRecorrente),
}

struct Formulario {
    original: Option<Despesa>,
    descricao: Campo,
    valor: Campo,
    vencimento: Campo,
    observacoes: Campo,
    categoria: Option<Id>,
    seletor: SeletorComCriacao,
    pago_em: Option<NaiveDate>,
    repetir: Option<Frequencia>,
}

impl Formulario {
    fn novo(hoje: NaiveDate, categoria: Option<Id>) -> Self {
        Self {
            original: None,
            descricao: Campo::default(),
            valor: Campo::default(),
            vencimento: Campo::data(hoje),
            observacoes: Campo::default(),
            categoria,
            seletor: SeletorComCriacao::default(),
            pago_em: Some(hoje),
            repetir: None,
        }
    }

    fn de(d: &Despesa) -> Self {
        Self {
            original: Some(d.clone()),
            descricao: Campo::novo(&d.descricao),
            valor: Campo::dinheiro(d.valor),
            vencimento: Campo::data(d.vencimento),
            observacoes: Campo::novo(&d.observacoes),
            pago_em: d.pago_em,
            ..Self::novo(d.vencimento, Some(d.categoria_id))
        }
    }

    fn ler(&mut self) -> Option<Despesa> {
        let descricao = self.descricao.ler_obrigatorio();
        let valor = self.valor.ler_dinheiro();
        let vencimento = self.vencimento.ler(data::ler);
        Some(Despesa {
            id: self.original.as_ref().map_or(NOVO, |d| d.id),
            categoria_id: self.categoria?,
            recorrente_id: self.original.as_ref().and_then(|d| d.recorrente_id),
            descricao: descricao?,
            valor: valor?,
            vencimento: vencimento?,
            pago_em: self.pago_em,
            observacoes: self.observacoes.texto.trim().to_owned(),
        })
    }
}

impl Tela {
    pub fn recarregar(&mut self) {
        self.dados = None;
    }

    fn carregar(&self, c: &mut Contexto<'_>, mes: NaiveDate) -> Resultado<Dados> {
        // O programa pode ter ficado aberto na virada do mês.
        c.app.lancar_recorrentes(c.app.hoje())?;
        Ok(Dados {
            despesas: c.app.despesas_do_mes(mes)?,
            recorrentes: c.app.despesas_recorrentes()?,
            categorias: c.app.itens_da_lista(Lista::CategoriaDespesa)?,
        })
    }

    pub fn mostrar(&mut self, ui: &mut Ui, c: &mut Contexto<'_>) {
        let hoje = c.app.hoje();
        let mes = *self.mes.get_or_insert(data::primeiro_dia_do_mes(hoje));
        if self.dados.is_none() {
            let carregados = self.carregar(c, mes);
            self.dados = Some(c.avisos.conferir(carregados).unwrap_or_default());
        }
        lista::abas(
            ui,
            &mut self.aba,
            &[(Aba::Lancamentos, "Lançamentos"), (Aba::Recorrentes, "Recorrentes")],
        );
        match self.aba {
            Aba::Lancamentos => self.mostrar_lancamentos(ui, c, mes, hoje),
            Aba::Recorrentes => self.mostrar_recorrentes(ui, c),
        }
        self.mostrar_janela(ui, c, hoje);
    }

    fn mostrar_lancamentos(&mut self, ui: &mut Ui, c: &mut Contexto<'_>, mes: NaiveDate, hoje: NaiveDate) {
        let Some(dados) = &self.dados else { return };
        let mut abrir = None;
        let mut novo_mes = None;
        ui.horizontal(|ui| {
            if lista::botao_novo(ui, "Nova despesa") {
                let categoria = dados.categorias.first().map(|(id, _)| *id);
                abrir = Some(Janela::Despesa(Formulario::novo(hoje, categoria)));
            }
            lista::busca(ui, &mut self.busca, "Buscar por descrição");
            if botao::icone(ui, icones::CARET_LEFT, "Mês anterior") {
                novo_mes = Some(data::somar_meses(mes, -1, 1));
            }
            ui.strong(data::mes_por_extenso(mes));
            if botao::icone(ui, icones::CARET_RIGHT, "Próximo mês") {
                novo_mes = Some(data::somar_meses(mes, 1, 1));
            }
        });
        let soma = |pagas: bool| -> Dinheiro {
            dados.despesas.iter().filter(|d| d.pago_em.is_some() == pagas).map(|d| d.valor).sum()
        };
        ui.label(format!("Pagas: {}   •   A pagar: {}", soma(true), soma(false)));
        ui.add_space(6.0);

        let visiveis: Vec<&Despesa> =
            dados.despesas.iter().filter(|d| combina(&self.busca, &d.descricao, "")).collect();
        let vazio = if dados.despesas.is_empty() {
            "Nenhuma despesa neste mês."
        } else {
            "Nenhuma despesa encontrada."
        };
        let mut pagar = None;
        lista::tabela(
            ui,
            "despesas",
            &[
                ("Vencimento", Column::exact(95.0)),
                ("Descrição", Column::remainder().at_least(140.0).clip(true)),
                ("Categoria", Column::initial(120.0).clip(true)),
                ("Valor", Column::exact(110.0)),
                ("Situação", Column::exact(135.0)),
                ("", Column::exact(190.0)),
            ],
            visiveis.len(),
            vazio,
            |linha, i| {
                let d = visiveis[i];
                lista::texto(linha, data::escrever(d.vencimento));
                lista::texto(linha, &d.descricao);
                lista::texto(linha, nome_categoria(&dados.categorias, d.categoria_id));
                lista::texto(linha, d.valor.to_string());
                linha.col(|ui| match d.pago_em {
                    Some(dia) => lista::etiqueta(ui, &format!("Paga em {}", dia.format("%d/%m")), false),
                    None if d.vencimento < hoje => lista::etiqueta(ui, "Atrasada", true),
                    None => {
                        ui.label("A pagar");
                    }
                });
                linha.col(|ui| {
                    let (rotulo, novo) =
                        if d.pago_em.is_some() { ("Desfazer", None) } else { ("Pagar hoje", Some(hoje)) };
                    if ui.button(rotulo).clicked() {
                        pagar = Some((d.id, novo));
                    }
                    if botao::icone(ui, icones::PENCIL_SIMPLE, "Editar") {
                        abrir = Some(Janela::Despesa(Formulario::de(d)));
                    }
                    if botao::icone(ui, icones::TRASH, "Excluir") {
                        abrir = Some(Janela::Excluir(d.clone()));
                    }
                });
            },
        );
        if let Some((id, pago_em)) = pagar {
            let resultado = c.app.definir_pagamento_despesa(id, pago_em);
            if c.avisos.conferir(resultado).is_some() {
                let texto = if pago_em.is_some() { "Pagamento registrado." } else { "Pagamento desfeito." };
                c.avisos.sucesso(texto);
            }
            self.dados = None;
        }
        if novo_mes.is_some() {
            self.mes = novo_mes;
            self.dados = None;
        }
        if abrir.is_some() {
            self.aberta = abrir;
        }
    }

    fn mostrar_recorrentes(&mut self, ui: &mut Ui, c: &mut Contexto<'_>) {
        let Some(dados) = &self.dados else { return };
        ui.label(
            "Lançadas sozinhas a cada vencimento. Para criar, use \"Nova despesa\" e escolha a repetição.",
        );
        ui.add_space(6.0);
        let mut abrir = None;
        let mut alternar = None;
        lista::tabela(
            ui,
            "recorrentes",
            &[
                ("Descrição", Column::remainder().at_least(140.0).clip(true)),
                ("Categoria", Column::initial(120.0).clip(true)),
                ("Valor", Column::exact(110.0)),
                ("Repete", Column::exact(80.0)),
                ("Próxima", Column::exact(95.0)),
                ("", Column::exact(180.0)),
            ],
            dados.recorrentes.len(),
            "Nenhuma despesa recorrente.",
            |linha, i| {
                let r = &dados.recorrentes[i];
                lista::texto(linha, &r.descricao);
                lista::texto(linha, nome_categoria(&dados.categorias, r.categoria_id));
                lista::texto(linha, r.valor.to_string());
                lista::texto(linha, r.frequencia.rotulo());
                lista::texto(
                    linha,
                    if r.ativo { data::escrever(r.proximo_vencimento) } else { "Pausada".to_owned() },
                );
                linha.col(|ui| {
                    if ui.button(if r.ativo { "Pausar" } else { "Retomar" }).clicked() {
                        alternar = Some(DespesaRecorrente { ativo: !r.ativo, ..r.clone() });
                    }
                    if botao::icone(ui, icones::PENCIL_SIMPLE, "Editar") {
                        let mut f = Formulario::novo(r.proximo_vencimento, Some(r.categoria_id));
                        f.descricao = Campo::novo(&r.descricao);
                        f.valor = Campo::dinheiro(r.valor);
                        abrir = Some(Janela::Recorrente(r.clone(), f));
                    }
                    if botao::icone(ui, icones::TRASH, "Excluir") {
                        abrir = Some(Janela::ExcluirRecorrente(r.clone()));
                    }
                });
            },
        );
        if let Some(modelo) = alternar {
            let resultado = c.app.salvar_recorrente(&modelo);
            if c.avisos.conferir(resultado).is_some() {
                c.avisos.sucesso(if modelo.ativo {
                    "Recorrência retomada."
                } else {
                    "Recorrência pausada."
                });
            }
            self.dados = None;
        }
        if abrir.is_some() {
            self.aberta = abrir;
        }
    }

    fn mostrar_janela(&mut self, ui: &mut Ui, c: &mut Contexto<'_>, hoje: NaiveDate) {
        let Some(mut janela) = self.aberta.take() else { return };
        let mut criar_categoria = None;
        let categorias = self.dados.as_ref().map(|d| d.categorias.as_slice()).unwrap_or_default();
        let manter = match &mut janela {
            Janela::Despesa(f) => {
                let nova = f.original.is_none();
                let titulo = if nova { "Nova despesa" } else { "Editar despesa" };
                let acao = formulario(ui.ctx(), titulo, 520.0, "Salvar", |ui| {
                    f.descricao.mostrar(ui, "Descrição *");
                    ui.columns(2, |col| {
                        f.valor.mostrar_dinheiro(&mut col[0], "Valor *");
                        f.vencimento.mostrar_data(&mut col[1], "Vencimento *");
                    });
                    criar_categoria = f.seletor.mostrar(ui, "Categoria", &mut f.categoria, categorias);
                    if categorias.iter().any(|(id, nome)| Some(*id) == f.categoria && nome == "Embalagens") {
                        ui.weak("Se a embalagem está nos Insumos, registre como compra para não contar duas vezes.");
                    }
                    let mut paga = f.pago_em.is_some();
                    if ui.checkbox(&mut paga, "Já foi paga").changed() {
                        f.pago_em = paga.then_some(hoje);
                    }
                    if let Some(dia) = f.pago_em {
                        ui.weak(format!("Entra no caixa em {}.", data::escrever(dia)));
                    }
                    if nova {
                        ui.horizontal(|ui| {
                            ui.label("Repete:");
                            ui.radio_value(&mut f.repetir, None, "Não");
                            for &opcao in Frequencia::TODOS {
                                ui.radio_value(&mut f.repetir, Some(opcao), opcao.rotulo());
                            }
                        });
                    }
                    f.observacoes.mostrar_multilinha(ui, "Observações");
                });
                match acao {
                    Acao::Nada => true,
                    Acao::Fechar => false,
                    Acao::Salvar => match f.ler() {
                        None => true,
                        Some(despesa) => {
                            let resultado = c.app.salvar_despesa(&despesa, f.repetir);
                            let salvou = c.avisos.conferir(resultado).is_some();
                            if salvou {
                                c.avisos.sucesso("Despesa salva.");
                                // Mostra o mês em que ela foi lançada.
                                self.mes = Some(data::primeiro_dia_do_mes(despesa.vencimento));
                                self.dados = None;
                            }
                            !salvou
                        }
                    },
                }
            }
            Janela::Recorrente(modelo, f) => {
                let acao = formulario(ui.ctx(), "Editar recorrência", 460.0, "Salvar", |ui| {
                    ui.label("Vale para os próximos lançamentos. Os já criados não mudam.");
                    f.descricao.mostrar(ui, "Descrição *");
                    f.valor.mostrar_dinheiro(ui, "Valor *");
                    criar_categoria = f.seletor.mostrar(ui, "Categoria", &mut f.categoria, categorias);
                });
                match acao {
                    Acao::Nada => true,
                    Acao::Fechar => false,
                    Acao::Salvar => match f.ler() {
                        None => true,
                        Some(lido) => {
                            let novo = DespesaRecorrente {
                                categoria_id: lido.categoria_id,
                                descricao: lido.descricao,
                                valor: lido.valor,
                                ..modelo.clone()
                            };
                            let resultado = c.app.salvar_recorrente(&novo);
                            let salvou = c.avisos.conferir(resultado).is_some();
                            if salvou {
                                c.avisos.sucesso("Recorrência salva.");
                                self.dados = None;
                            }
                            !salvou
                        }
                    },
                }
            }
            Janela::Excluir(d) => {
                let mensagem = format!("\"{}\", de {}, será apagada.", d.descricao, d.valor);
                match confirmar(ui.ctx(), "Excluir despesa?", &mensagem, "Excluir") {
                    None => true,
                    Some(sim) => {
                        if sim {
                            let resultado = c.app.excluir_despesa(d);
                            if c.avisos.conferir(resultado).is_some() {
                                c.avisos.sucesso("Despesa excluída.");
                            }
                            self.dados = None;
                        }
                        false
                    }
                }
            }
            Janela::ExcluirRecorrente(r) => {
                let mensagem =
                    format!("\"{}\" não será mais lançada. As despesas já criadas continuam.", r.descricao);
                match confirmar(ui.ctx(), "Excluir recorrência?", &mensagem, "Excluir") {
                    None => true,
                    Some(sim) => {
                        if sim {
                            let resultado = c.app.excluir_recorrente(r.id);
                            if c.avisos.conferir(resultado).is_some() {
                                c.avisos.sucesso("Recorrência excluída.");
                            }
                            self.dados = None;
                        }
                        false
                    }
                }
            }
        };
        if let Some(nome) = criar_categoria {
            let resultado = c.app.criar_item_da_lista(Lista::CategoriaDespesa, &nome);
            if let (Some(id), Janela::Despesa(f) | Janela::Recorrente(_, f)) =
                (c.avisos.conferir(resultado), &mut janela)
            {
                f.categoria = Some(id);
            }
            self.dados = None;
        }
        if manter {
            self.aberta = Some(janela);
        }
    }
}

fn nome_categoria(categorias: &[(Id, String)], id: Id) -> &str {
    categorias.iter().find(|(c, _)| *c == id).map_or("", |(_, nome)| nome)
}
