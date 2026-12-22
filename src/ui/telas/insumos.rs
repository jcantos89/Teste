use std::collections::HashMap;

use chrono::NaiveDate;
use eframe::egui::Ui;
use egui_extras::Column;
use egui_phosphor::regular as icones;

use super::formularios::{
    Desfecho, FormularioFornecedor, FormularioInsumo, concluir, preco, seletor_fornecedor,
};
use super::{Contexto, excluir_cadastro, nome_na_lista};
use crate::application::cadastros::{Cadastro, Lista};
use crate::domain::data;
use crate::domain::dinheiro::Dinheiro;
use crate::domain::insumo::{Compra, CompraItem, FormaPagamentoCompra, Fornecedor, Insumo};
use crate::domain::quantidade::Quantidade;
use crate::domain::texto::combina;
use crate::domain::{Id, NOVO};
use crate::erro::Resultado;
use crate::ui::componentes::campo::Campo;
use crate::ui::componentes::janela::{Acao, confirmar, formulario};
use crate::ui::componentes::seletor::{filtro_categoria, seletor};
use crate::ui::componentes::{botao, lista};

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Aba {
    #[default]
    Insumos,
    Compras,
    Fornecedores,
}

#[derive(Default)]
pub struct Tela {
    dados: Option<Dados>,
    aba: Aba,
    busca: String,
    categoria: Option<Id>,
    so_baixo: bool,
    inativos: bool,
    aberta: Option<Janela>,
}

#[derive(Default)]
struct Dados {
    insumos: Vec<Insumo>,
    fornecedores: Vec<Fornecedor>,
    categorias: Vec<(Id, String)>,
    compras: Vec<Compra>,
}

enum Janela {
    Insumo(Box<FormularioInsumo>),
    Compra(Box<FormularioCompra>),
    Fornecedor(FormularioFornecedor),
    Excluir(Cadastro, Id, String),
    CancelarCompra(Compra),
}

#[derive(Default)]
struct LinhaCompra {
    insumo: Option<Id>,
    quantidade: Campo,
    valor: Campo,
}

struct FormularioCompra {
    data: Campo,
    fornecedor: Option<Id>,
    forma: FormaPagamentoCompra,
    paga: bool,
    vencimento: Campo,
    linhas: Vec<LinhaCompra>,
    novo_insumo: Option<FormularioInsumo>,
    novo_fornecedor: Option<FormularioFornecedor>,
}

impl FormularioCompra {
    fn novo(hoje: NaiveDate, insumo: Option<&Insumo>) -> Self {
        Self {
            data: Campo::data(hoje),
            fornecedor: insumo.and_then(|i| i.fornecedor_id),
            forma: FormaPagamentoCompra::Pix,
            paga: true,
            vencimento: Campo::data(hoje),
            linhas: vec![LinhaCompra { insumo: insumo.map(|i| i.id), ..LinhaCompra::default() }],
            novo_insumo: None,
            novo_fornecedor: None,
        }
    }

    fn total(&self) -> Dinheiro {
        self.linhas.iter().filter_map(|l| l.valor.texto.parse::<Dinheiro>().ok()).sum()
    }

    fn ler(&mut self, insumos: &HashMap<Id, &Insumo>) -> Option<Compra> {
        // Linhas deixadas em branco não atrapalham.
        if self.linhas.len() > 1 {
            self.linhas.retain(|l| l.insumo.is_some() || !l.quantidade.vazio() || !l.valor.vazio());
        }
        let dia = self.data.ler(data::ler);
        let vencimento = if self.paga { dia } else { self.vencimento.ler(data::ler) };
        // Percorre todas as linhas antes de desistir, para mostrar todos os erros.
        let itens: Vec<Option<CompraItem>> = self
            .linhas
            .iter_mut()
            .map(|l| {
                let insumo = l.insumo.and_then(|id| insumos.get(&id));
                let fator = insumo.map_or(1, |i| i.fator_conversao);
                let quantidade = l.quantidade.ler(|t| Quantidade::ler(t, fator));
                let valor_total = l.valor.ler_dinheiro();
                Some(CompraItem { insumo_id: insumo?.id, quantidade: quantidade?, valor_total: valor_total? })
            })
            .collect();
        let dia = dia?;
        Some(Compra {
            id: NOVO,
            data: dia,
            fornecedor_id: self.fornecedor,
            total: Dinheiro::ZERO,
            forma_pagamento: self.forma,
            vencimento: vencimento?,
            pago_em: self.paga.then_some(dia),
            cancelada_em: None,
            observacoes: String::new(),
            itens: itens.into_iter().collect::<Option<_>>()?,
        })
    }
}

impl Tela {
    pub fn recarregar(&mut self) {
        self.dados = None;
    }

    fn carregar(c: &Contexto<'_>) -> Resultado<Dados> {
        Ok(Dados {
            insumos: c.app.insumos()?,
            fornecedores: c.app.fornecedores()?,
            categorias: c.app.itens_da_lista(Lista::CategoriaInsumo)?,
            compras: c.app.compras()?,
        })
    }

    pub fn mostrar(&mut self, ui: &mut Ui, c: &mut Contexto<'_>) {
        if self.dados.is_none() {
            let carregados = Self::carregar(c);
            self.dados = Some(c.avisos.conferir(carregados).unwrap_or_default());
        }
        let antes = self.aba;
        let opcoes =
            [(Aba::Insumos, "Insumos"), (Aba::Compras, "Compras"), (Aba::Fornecedores, "Fornecedores")];
        lista::abas(ui, &mut self.aba, &opcoes);
        if antes != self.aba {
            self.busca.clear();
        }
        match self.aba {
            Aba::Insumos => self.mostrar_insumos(ui, c),
            Aba::Compras => self.mostrar_compras(ui, c),
            Aba::Fornecedores => self.mostrar_fornecedores(ui, c),
        }
        self.mostrar_janela(ui, c);
    }

    fn mostrar_insumos(&mut self, ui: &mut Ui, c: &mut Contexto<'_>) {
        let Some(dados) = &self.dados else { return };
        let mut abrir = None;
        ui.horizontal_wrapped(|ui| {
            if lista::botao_novo(ui, "Novo insumo") {
                abrir = Some(Janela::Insumo(Box::default()));
            }
            if ui.button("Registrar compra").clicked() {
                abrir = Some(Janela::Compra(Box::new(FormularioCompra::novo(c.app.hoje(), None))));
            }
            lista::busca(ui, &mut self.busca, "Buscar por nome");
            filtro_categoria(
                ui,
                &mut self.categoria,
                dados.categorias.iter().map(|(id, nome)| (*id, nome.as_str())),
            );
            ui.checkbox(&mut self.so_baixo, "Só estoque baixo");
            ui.checkbox(&mut self.inativos, "Mostrar inativos");
        });
        let baixos = dados.insumos.iter().filter(|i| i.ativo && i.estoque_baixo()).count();
        if baixos > 0 {
            let texto = if baixos == 1 {
                "1 insumo no estoque mínimo ou abaixo dele".to_owned()
            } else {
                format!("{baixos} insumos no estoque mínimo ou abaixo dele")
            };
            lista::etiqueta(ui, &format!("{} {texto}", icones::WARNING), true);
        }
        ui.add_space(6.0);

        let visiveis: Vec<&Insumo> = dados
            .insumos
            .iter()
            .filter(|i| i.ativo || self.inativos)
            .filter(|i| self.categoria.is_none_or(|id| id == i.categoria_id))
            .filter(|i| !self.so_baixo || i.estoque_baixo())
            .filter(|i| combina(&self.busca, &i.nome, ""))
            .collect();
        let vazio = if dados.insumos.is_empty() {
            "Nenhum insumo ainda. Clique em \"Novo insumo\" para começar."
        } else {
            "Nenhum insumo encontrado."
        };
        let mut reativar = None;
        lista::tabela(
            ui,
            "insumos",
            &[
                ("Nome", Column::remainder().at_least(130.0).clip(true)),
                ("Categoria", Column::initial(95.0).clip(true)),
                ("Custo médio", Column::exact(125.0)),
                ("Última compra", Column::exact(125.0)),
                ("Estoque", Column::exact(95.0)),
                ("Mínimo", Column::exact(80.0)),
                ("", Column::exact(135.0)),
            ],
            visiveis.len(),
            vazio,
            |linha, indice| {
                let i = visiveis[indice];
                let un = i.unidade.codigo();
                lista::texto(linha, &i.nome);
                lista::texto(linha, nome_na_lista(&dados.categorias, i.categoria_id));
                lista::texto(linha, format!("{}/{un}", preco(i)));
                let ultima = i.custo_ultima_compra.preco_por(i.fator_conversao).unwrap_or_default();
                lista::texto(linha, format!("{ultima}/{un}"));
                linha.col(|ui| {
                    let estoque = format!("{} {un}", i.estoque_atual.escrever(i.fator_conversao));
                    if i.ativo && i.estoque_baixo() {
                        lista::etiqueta(ui, &format!("{} {estoque}", icones::WARNING), true);
                    } else {
                        ui.label(estoque);
                    }
                });
                lista::texto(linha, i.estoque_minimo.escrever(i.fator_conversao));
                linha.col(|ui| {
                    if !i.ativo {
                        if ui.button("Reativar").clicked() {
                            reativar = Some(i.id);
                        }
                        return;
                    }
                    if botao::icone(ui, icones::SHOPPING_CART, "Registrar compra deste insumo") {
                        abrir = Some(Janela::Compra(Box::new(FormularioCompra::novo(c.app.hoje(), Some(i)))));
                    }
                    if botao::icone(ui, icones::PENCIL_SIMPLE, "Editar") {
                        abrir = Some(Janela::Insumo(Box::new(FormularioInsumo::de(i))));
                    }
                    if botao::icone(ui, icones::TRASH, "Excluir") {
                        abrir = Some(Janela::Excluir(Cadastro::Insumo, i.id, i.nome.clone()));
                    }
                });
            },
        );
        if let Some(id) = reativar {
            let resultado = c.app.reativar(Cadastro::Insumo, id);
            c.avisos.conferir(resultado);
            self.dados = None;
        }
        if abrir.is_some() {
            self.aberta = abrir;
        }
    }

    fn mostrar_compras(&mut self, ui: &mut Ui, c: &mut Contexto<'_>) {
        let Some(dados) = &self.dados else { return };
        let hoje = c.app.hoje();
        let mut abrir = None;
        let mut pagar = None;
        ui.horizontal(|ui| {
            if lista::botao_novo(ui, "Registrar compra") {
                abrir = Some(Janela::Compra(Box::new(FormularioCompra::novo(hoje, None))));
            }
            lista::busca(ui, &mut self.busca, "Buscar por insumo ou fornecedor");
        });
        ui.add_space(6.0);
        let insumos: HashMap<Id, &Insumo> = dados.insumos.iter().map(|i| (i.id, i)).collect();
        let visiveis: Vec<(&Compra, &str, String)> = dados
            .compras
            .iter()
            .map(|x| {
                let fornecedor = x
                    .fornecedor_id
                    .and_then(|id| dados.fornecedores.iter().find(|f| f.id == id))
                    .map_or("", |f| f.nome.as_str());
                let itens: Vec<String> = x
                    .itens
                    .iter()
                    .filter_map(|item| insumos.get(&item.insumo_id).map(|i| (item, i)))
                    .map(|(item, i)| {
                        format!(
                            "{} {} {}",
                            item.quantidade.escrever(i.fator_conversao),
                            i.unidade.codigo(),
                            i.nome
                        )
                    })
                    .collect();
                (x, fornecedor, itens.join(", "))
            })
            .filter(|(_, f, itens)| combina(&self.busca, f, "") || combina(&self.busca, itens, ""))
            .collect();
        let vazio = if dados.compras.is_empty() {
            "Nenhuma compra registrada."
        } else {
            "Nenhuma compra encontrada."
        };
        lista::tabela(
            ui,
            "compras",
            &[
                ("Data", Column::exact(90.0)),
                ("Itens", Column::remainder().at_least(160.0).clip(true)),
                ("Fornecedor", Column::initial(120.0).clip(true)),
                ("Total", Column::exact(105.0)),
                ("Situação", Column::exact(145.0)),
                ("", Column::exact(145.0)),
            ],
            visiveis.len(),
            vazio,
            |linha, i| {
                let (x, fornecedor, itens) = &visiveis[i];
                lista::texto(linha, data::escrever(x.data));
                lista::texto(linha, itens);
                lista::texto(linha, *fornecedor);
                lista::texto(linha, x.total.to_string());
                linha.col(|ui| match (x.cancelada_em, x.pago_em) {
                    (Some(_), _) => {
                        ui.weak("Cancelada");
                    }
                    (None, Some(dia)) => {
                        lista::etiqueta(ui, &format!("Paga em {}", dia.format("%d/%m")), false)
                    }
                    (None, None) => {
                        let texto = format!("Vence em {}", x.vencimento.format("%d/%m"));
                        if x.vencimento < hoje {
                            lista::etiqueta(ui, "Atrasada", true)
                        } else {
                            _ = ui.label(texto)
                        }
                    }
                });
                linha.col(|ui| {
                    if x.cancelada_em.is_some() {
                        return;
                    }
                    let (rotulo, novo) =
                        if x.pago_em.is_some() { ("Desfazer", None) } else { ("Pagar hoje", Some(hoje)) };
                    if ui.button(rotulo).clicked() {
                        pagar = Some((x.id, novo));
                    }
                    if botao::icone(ui, icones::X_CIRCLE, "Cancelar compra") {
                        abrir = Some(Janela::CancelarCompra((*x).clone()));
                    }
                });
            },
        );
        if let Some((id, pago_em)) = pagar {
            let resultado = c.app.definir_pagamento_compra(id, pago_em);
            if c.avisos.conferir(resultado).is_some() {
                let texto = if pago_em.is_some() { "Pagamento registrado." } else { "Pagamento desfeito." };
                c.avisos.sucesso(texto);
            }
            self.dados = None;
        }
        if abrir.is_some() {
            self.aberta = abrir;
        }
    }

    fn mostrar_fornecedores(&mut self, ui: &mut Ui, c: &mut Contexto<'_>) {
        let Some(dados) = &self.dados else { return };
        let mut abrir = None;
        let mut reativar = None;
        ui.horizontal(|ui| {
            if lista::botao_novo(ui, "Novo fornecedor") {
                abrir = Some(Janela::Fornecedor(FormularioFornecedor::default()));
            }
            lista::busca(ui, &mut self.busca, "Buscar por nome ou telefone");
            ui.checkbox(&mut self.inativos, "Mostrar inativos");
        });
        ui.add_space(6.0);
        let visiveis: Vec<&Fornecedor> = dados
            .fornecedores
            .iter()
            .filter(|f| (f.ativo || self.inativos) && combina(&self.busca, &f.nome, &f.telefone))
            .collect();
        lista::tabela(
            ui,
            "fornecedores",
            &[
                ("Nome", Column::initial(220.0).clip(true)),
                ("Telefone", Column::exact(140.0)),
                ("Observações", Column::remainder().clip(true)),
                ("", Column::exact(95.0)),
            ],
            visiveis.len(),
            "Nenhum fornecedor para mostrar.",
            |linha, i| {
                let f = visiveis[i];
                lista::texto(linha, &f.nome);
                lista::texto(linha, &f.telefone);
                lista::texto(linha, &f.observacoes);
                linha.col(|ui| {
                    if !f.ativo {
                        if ui.button("Reativar").clicked() {
                            reativar = Some(f.id);
                        }
                        return;
                    }
                    if botao::icone(ui, icones::PENCIL_SIMPLE, "Editar") {
                        abrir = Some(Janela::Fornecedor(FormularioFornecedor::de(f)));
                    }
                    if botao::icone(ui, icones::TRASH, "Excluir") {
                        abrir = Some(Janela::Excluir(Cadastro::Fornecedor, f.id, f.nome.clone()));
                    }
                });
            },
        );
        if let Some(id) = reativar {
            let resultado = c.app.reativar(Cadastro::Fornecedor, id);
            c.avisos.conferir(resultado);
            self.dados = None;
        }
        if abrir.is_some() {
            self.aberta = abrir;
        }
    }

    fn mostrar_janela(&mut self, ui: &mut Ui, c: &mut Contexto<'_>) {
        let (Some(mut janela), Some(dados)) = (self.aberta.take(), &self.dados) else { return };
        let mut mudou = false;
        let manter = match &mut janela {
            Janela::Insumo(f) => f.mostrar(ui, c) == Desfecho::Aberta,
            Janela::Compra(f) => mostrar_compra(ui, c, f, dados, &mut mudou),
            Janela::Fornecedor(f) => f.mostrar(ui, c) == Desfecho::Aberta,
            Janela::Excluir(tipo, id, nome) => {
                let mensagem = format!("\"{nome}\" sairá da lista.");
                match confirmar(ui.ctx(), "Excluir cadastro?", &mensagem, "Excluir") {
                    None => true,
                    Some(sim) => {
                        if sim {
                            excluir_cadastro(c, *tipo, *id);
                        }
                        false
                    }
                }
            }
            Janela::CancelarCompra(compra) => {
                let mensagem = "Os itens sairão do estoque e o valor sairá das despesas.";
                match confirmar(ui.ctx(), "Cancelar compra?", mensagem, "Cancelar compra") {
                    None => true,
                    Some(sim) => {
                        if sim {
                            let resultado = c.app.cancelar_compra(compra);
                            if c.avisos.conferir(resultado).is_some() {
                                c.avisos.sucesso("Compra cancelada.");
                            }
                        }
                        false
                    }
                }
            }
        };
        if manter {
            self.aberta = Some(janela);
        }
        if !manter || mudou {
            self.dados = None;
        }
    }
}

/// Verdadeiro enquanto a janela deve continuar aberta.
fn mostrar_compra(
    ui: &mut Ui,
    c: &mut Contexto<'_>,
    f: &mut FormularioCompra,
    dados: &Dados,
    mudou: &mut bool,
) -> bool {
    let insumos: HashMap<Id, &Insumo> = dados.insumos.iter().map(|i| (i.id, i)).collect();
    let opcoes: Vec<(Id, String)> =
        dados.insumos.iter().filter(|i| i.ativo).map(|i| (i.id, i.nome.clone())).collect();
    let acao = formulario(ui.ctx(), "Registrar compra", 640.0, "Registrar compra", |ui| {
        ui.columns(2, |col| {
            f.data.mostrar_data(&mut col[0], "Data *");
            if seletor_fornecedor(&mut col[1], &mut f.fornecedor, &dados.fornecedores) {
                f.novo_fornecedor = Some(FormularioFornecedor::default());
            }
        });
        ui.separator();
        let mut remover = None;
        let varias = f.linhas.len() > 1;
        for (i, linha) in f.linhas.iter_mut().enumerate() {
            ui.push_id(i, |ui| {
                ui.columns(3, |col| {
                    seletor(
                        &mut col[0],
                        "Insumo *",
                        "insumo",
                        &mut linha.insumo,
                        &opcoes,
                        "Escolha o insumo",
                    );
                    let un = linha.insumo.and_then(|id| insumos.get(&id)).map_or("", |i| i.unidade.codigo());
                    let rotulo = if un.is_empty() {
                        "Quantidade *".to_owned()
                    } else {
                        format!("Quantidade ({un}) *")
                    };
                    linha.quantidade.mostrar(&mut col[1], &rotulo);
                    linha.valor.mostrar_dinheiro(&mut col[2], "Valor total do item *");
                    if varias && col[2].small_button("Remover item").clicked() {
                        remover = Some(i);
                    }
                });
            });
        }
        if let Some(i) = remover {
            f.linhas.remove(i);
        }
        ui.horizontal(|ui| {
            if ui.button(format!("{} Adicionar item", icones::PLUS)).clicked() {
                f.linhas.push(LinhaCompra::default());
            }
            if ui.button(format!("{} Cadastrar insumo", icones::PLUS)).clicked() {
                f.novo_insumo = Some(FormularioInsumo::default());
            }
            ui.strong(format!("Total: {}", f.total()));
        });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.label("Pagamento:");
            for &forma in FormaPagamentoCompra::TODOS {
                ui.radio_value(&mut f.forma, forma, forma.rotulo());
            }
        });
        ui.checkbox(&mut f.paga, "Já foi paga");
        if !f.paga {
            f.vencimento.mostrar_data(ui, "Vencimento *");
        }
    });
    if let Some(novo) = &mut f.novo_insumo {
        let desfecho = novo.mostrar(ui, c);
        if let Some(id) = concluir(&mut f.novo_insumo, desfecho) {
            // Entra na primeira linha sem insumo, ou em uma nova.
            match f.linhas.iter_mut().find(|l| l.insumo.is_none()) {
                Some(linha) => linha.insumo = Some(id),
                None => f.linhas.push(LinhaCompra { insumo: Some(id), ..LinhaCompra::default() }),
            }
            *mudou = true;
        }
    }
    if let Some(novo) = &mut f.novo_fornecedor {
        let desfecho = novo.mostrar(ui, c);
        if let Some(id) = concluir(&mut f.novo_fornecedor, desfecho) {
            f.fornecedor = Some(id);
            *mudou = true;
        }
    }
    match acao {
        Acao::Nada => true,
        Acao::Fechar => false,
        Acao::Salvar => {
            if f.linhas.iter().any(|l| l.insumo.is_none() && !(l.quantidade.vazio() && l.valor.vazio())) {
                c.avisos.alerta("Escolha o insumo de cada item.");
            }
            let Some(compra) = f.ler(&insumos) else { return true };
            let resultado = c.app.registrar_compra(&compra);
            let salvou = c.avisos.conferir(resultado).is_some();
            if salvou {
                c.avisos.sucesso("Compra registrada e estoque atualizado.");
            }
            !salvou
        }
    }
}
