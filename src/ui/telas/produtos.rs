use eframe::egui::{RichText, Ui};
use egui_extras::Column;
use egui_phosphor::regular as icones;

use super::formularios::{FormularioCategoria, FormularioInsumo, concluir};
use super::{Contexto, excluir_cadastro};
use crate::application::Aplicacao;
use crate::application::cadastros::Cadastro;
use crate::application::produtos::ProdutoCalculado;
use crate::domain::dinheiro::Dinheiro;
use crate::domain::insumo::Insumo;
use crate::domain::percentual::Percentual;
use crate::domain::precificacao::TabelaDeCustos;
use crate::domain::produto::{CategoriaProduto, Componente, FichaItem, Produto};
use crate::domain::quantidade::{CustoUnitario, Quantidade};
use crate::domain::texto::combina;
use crate::domain::{Id, NOVO};
use crate::erro::Resultado;
use crate::ui::componentes::campo::Campo;
use crate::ui::componentes::janela::{Acao, confirmar, formulario};
use crate::ui::componentes::seletor::{com_botao, filtro_categoria, seletor};
use crate::ui::componentes::{botao, lista};
use crate::ui::tema;

#[derive(Default)]
pub struct Tela {
    dados: Option<Dados>,
    busca: String,
    categoria: Option<Id>,
    so_revisar: bool,
    inativos: bool,
    aberta: Option<Janela>,
}

#[derive(Default)]
struct Dados {
    produtos: Vec<ProdutoCalculado>,
    insumos: Vec<Insumo>,
    categorias: Vec<CategoriaProduto>,
    custos: TabelaDeCustos,
}

enum Janela {
    Produto(Box<Formulario>),
    Revisar(Box<ProdutoCalculado>),
    Excluir(Id, String),
}

struct Formulario {
    id: Id,
    nome: Campo,
    tamanho: Campo,
    categoria: Option<Id>,
    margem: Campo,
    preco_manual: bool,
    preco: Campo,
    ficha: Vec<LinhaFicha>,
    novo_insumo: Option<FormularioInsumo>,
    nova_categoria: Option<FormularioCategoria>,
}

#[derive(Default)]
struct LinhaFicha {
    componente: Option<Componente>,
    quantidade: Campo,
}

impl Formulario {
    fn novo(categoria: Option<Id>) -> Self {
        Self {
            id: NOVO,
            nome: Campo::default(),
            tamanho: Campo::default(),
            categoria,
            margem: Campo::percentual(Percentual::de_centesimos(6000)),
            preco_manual: false,
            preco: Campo::default(),
            ficha: vec![LinhaFicha::default()],
            novo_insumo: None,
            nova_categoria: None,
        }
    }

    fn de(p: &Produto) -> Self {
        Self {
            id: p.id,
            nome: Campo::novo(&p.nome),
            tamanho: Campo::novo(&p.tamanho),
            categoria: Some(p.categoria_id),
            margem: Campo::percentual(p.margem_desejada),
            preco_manual: p.preco_manual,
            preco: Campo::dinheiro_ou_vazio(p.preco_venda),
            novo_insumo: None,
            nova_categoria: None,
            ficha: p
                .ficha
                .iter()
                .map(|i| LinhaFicha {
                    componente: Some(i.componente),
                    quantidade: match i.quantidade {
                        Quantidade::ZERO => Campo::default(),
                        informada => Campo::novo(informada.escrever(1)),
                    },
                })
                .collect(),
        }
    }

    /// Produto como está na tela, ignorando o que ainda não dá para ler.
    fn rascunho(&self) -> Produto {
        Produto {
            id: self.id,
            nome: self.nome.texto.clone(),
            categoria_id: self.categoria.unwrap_or_default(),
            tamanho: self.tamanho.texto.clone(),
            margem_desejada: self.margem.texto.parse().unwrap_or_default(),
            preco_venda: self.preco.texto.parse().unwrap_or_default(),
            preco_manual: self.preco_manual,
            custo_revisado: CustoUnitario::ZERO,
            ativo: true,
            ficha: self
                .ficha
                .iter()
                .filter_map(|l| {
                    // Em branco = a informar.
                    let quantidade = match l.quantidade.texto.trim() {
                        "" => Quantidade::ZERO,
                        texto => Quantidade::ler(texto, 1).ok()?,
                    };
                    Some(FichaItem { componente: l.componente?, quantidade })
                })
                .collect(),
        }
    }

    fn ler(&mut self) -> Option<Produto> {
        self.ficha.retain(|l| l.componente.is_some() || !l.quantidade.vazio());
        let nome = self.nome.ler_obrigatorio();
        let margem = self.margem.ler(str::parse::<Percentual>);
        let preco = if self.preco_manual { self.preco.ler_dinheiro() } else { Some(Dinheiro::ZERO) };
        let mut completa = true;
        for linha in &mut self.ficha {
            completa &= linha.quantidade.ler_opcional(|t| Quantidade::ler(t, 1)).is_some()
                && linha.componente.is_some();
        }
        (nome.is_some() && margem.is_some() && preco.is_some() && completa && self.categoria.is_some())
            .then(|| self.rascunho())
    }
}

impl Tela {
    pub fn recarregar(&mut self) {
        self.dados = None;
    }

    fn carregar(c: &Contexto<'_>) -> Resultado<Dados> {
        Ok(Dados {
            produtos: c.app.produtos()?,
            insumos: c.app.insumos()?,
            categorias: c.app.categorias_produto()?,
            custos: c.app.tabela_de_custos()?,
        })
    }

    pub fn mostrar(&mut self, ui: &mut Ui, c: &mut Contexto<'_>) {
        if self.dados.is_none() {
            let carregados = Self::carregar(c);
            self.dados = Some(c.avisos.conferir(carregados).unwrap_or_default());
        }
        let Some(dados) = &self.dados else { return };
        let mut abrir = None;
        ui.horizontal_wrapped(|ui| {
            if lista::botao_novo(ui, "Novo produto") {
                let categoria = self.categoria.or(dados.categorias.first().map(|x| x.id));
                abrir = Some(Janela::Produto(Box::new(Formulario::novo(categoria))));
            }
            lista::busca(ui, &mut self.busca, "Buscar por nome");
            filtro_categoria(
                ui,
                &mut self.categoria,
                dados.categorias.iter().map(|x| (x.id, x.nome.as_str())),
            );
            ui.checkbox(&mut self.so_revisar, "Só preços a revisar");
            ui.checkbox(&mut self.inativos, "Mostrar inativos");
        });
        let revisar = dados.produtos.iter().filter(|p| p.produto.ativo && p.revisar_preco).count();
        if revisar > 0 {
            let texto = if revisar == 1 {
                "O custo de 1 produto mudou. Revise o preço.".to_owned()
            } else {
                format!("O custo de {revisar} produtos mudou. Revise os preços.")
            };
            lista::etiqueta(ui, &format!("{} {texto}", icones::WARNING), true);
        }
        ui.add_space(6.0);

        let visiveis: Vec<&ProdutoCalculado> = dados
            .produtos
            .iter()
            .filter(|p| p.produto.ativo || self.inativos)
            .filter(|p| self.categoria.is_none_or(|id| id == p.produto.categoria_id))
            .filter(|p| !self.so_revisar || p.revisar_preco)
            .filter(|p| combina(&self.busca, &p.produto.nome, ""))
            .collect();
        let vazio = if dados.produtos.is_empty() {
            "Nenhum produto ainda. Cadastre os insumos e clique em \"Novo produto\", ou carregue o cardápio dos panfletos em Configurações."
        } else {
            "Nenhum produto encontrado."
        };
        let mut reativar = None;
        lista::tabela(
            ui,
            "produtos",
            &[
                ("Produto", Column::remainder().at_least(150.0).clip(true)),
                ("Categoria", Column::initial(105.0).clip(true)),
                ("Custo", Column::exact(90.0)),
                ("Sugerido", Column::exact(95.0)),
                ("Preço", Column::exact(95.0)),
                ("Margem real", Column::exact(95.0)),
                ("", Column::exact(180.0)),
            ],
            visiveis.len(),
            vazio,
            |linha, i| {
                let p = visiveis[i];
                lista::texto(linha, p.produto.nome_completo());
                lista::texto(linha, nome(&dados.categorias, p.produto.categoria_id));
                if p.receita_incompleta {
                    linha.col(|ui| lista::etiqueta(ui, "A completar", true));
                    lista::texto(linha, "—");
                } else {
                    lista::texto(linha, em_reais(p.custo).to_string());
                    lista::texto(linha, p.preco_sugerido.to_string());
                }
                linha.col(|ui| {
                    if p.produto.preco_venda == Dinheiro::ZERO {
                        lista::etiqueta(ui, "Sem preço", true);
                    } else {
                        ui.label(p.produto.preco_venda.to_string());
                    }
                });
                linha.col(|ui| mostrar_margem(ui, p));
                linha.col(|ui| {
                    if !p.produto.ativo {
                        if ui.button("Reativar").clicked() {
                            reativar = Some(p.produto.id);
                        }
                        return;
                    }
                    if botao::icone(ui, icones::PENCIL_SIMPLE, "Editar") {
                        abrir = Some(Janela::Produto(Box::new(Formulario::de(&p.produto))));
                    }
                    if botao::icone(ui, icones::TRASH, "Excluir") {
                        abrir = Some(Janela::Excluir(p.produto.id, p.produto.nome.clone()));
                    }
                    if p.revisar_preco && ui.button("Revisar").clicked() {
                        abrir = Some(Janela::Revisar(Box::new(p.clone())));
                    }
                });
            },
        );
        if let Some(id) = reativar {
            let resultado = c.app.reativar(Cadastro::Produto, id);
            c.avisos.conferir(resultado);
            self.dados = None;
        }
        if abrir.is_some() {
            self.aberta = abrir;
        }
        self.mostrar_janela(ui, c);
    }

    fn mostrar_janela(&mut self, ui: &mut Ui, c: &mut Contexto<'_>) {
        let (Some(mut janela), Some(dados)) = (self.aberta.take(), &self.dados) else { return };
        let mut mudou = false;
        let manter = match &mut janela {
            Janela::Produto(f) => mostrar_formulario(ui, c, f, dados, &mut mudou),
            Janela::Revisar(p) => mostrar_revisao(ui, c, p),
            Janela::Excluir(id, nome) => {
                let mensagem = format!("\"{nome}\" sairá da lista de produtos.");
                match confirmar(ui.ctx(), "Excluir produto?", &mensagem, "Excluir") {
                    None => true,
                    Some(sim) => {
                        if sim {
                            excluir_cadastro(c, Cadastro::Produto, *id);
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

/// Verdadeiro enquanto a janela deve continuar aberta. `mudou` pede para ler os dados de novo.
fn mostrar_formulario(
    ui: &mut Ui,
    c: &mut Contexto<'_>,
    f: &mut Formulario,
    dados: &Dados,
    mudou: &mut bool,
) -> bool {
    let categorias: Vec<(Id, String)> = dados.categorias.iter().map(|x| (x.id, x.nome.clone())).collect();
    let usados: Vec<Componente> = f.ficha.iter().filter_map(|l| l.componente).collect();
    let mut opcoes: Vec<(Componente, String)> = dados
        .insumos
        .iter()
        .map(|i| (Componente::Insumo(i.id), i.nome.clone(), i.ativo))
        .chain(dados.produtos.iter().filter(|p| p.produto.id != f.id || f.id == NOVO).map(|p| {
            let rotulo = format!("{} (produto)", p.produto.nome_completo());
            (Componente::Produto(p.produto.id), rotulo, p.produto.ativo)
        }))
        .filter(|(componente, _, ativo)| *ativo || usados.contains(componente))
        .map(|(componente, rotulo, _)| (componente, rotulo))
        .collect();
    opcoes.sort_by_cached_key(|(_, rotulo)| crate::domain::texto::normalizar(rotulo));

    let titulo = if f.id == NOVO { "Novo produto" } else { "Editar produto" };
    let acao = formulario(ui.ctx(), titulo, 660.0, "Salvar", |ui| {
        ui.columns(3, |col| {
            f.nome.mostrar(&mut col[0], "Nome *");
            if com_botao(&mut col[1], icones::PLUS, "Cadastrar categoria", |ui| {
                seletor(ui, "Categoria", "categoria", &mut f.categoria, &categorias, "Escolha");
            }) {
                f.nova_categoria = Some(FormularioCategoria::default());
            }
            f.tamanho.mostrar(&mut col[2], "Tamanho (opcional)");
        });
        ui.separator();
        ui.strong("Ficha técnica: o que vai em cada unidade vendida");
        let mut remover = None;
        for (i, linha) in f.ficha.iter_mut().enumerate() {
            ui.push_id(i, |ui| {
                ui.columns(3, |col| {
                    seletor(&mut col[0], "Item", "item", &mut linha.componente, &opcoes, "Escolha o item");
                    let unidade = linha.componente.map_or("", |x| unidade_do(x, &dados.insumos));
                    let rotulo = if unidade.is_empty() {
                        "Quantidade".to_owned()
                    } else {
                        format!("Quantidade ({unidade})")
                    };
                    linha.quantidade.mostrar(&mut col[1], &rotulo);
                    col[2].vertical(|ui| {
                        ui.label(RichText::new("Custo").size(13.0));
                        ui.horizontal(|ui| {
                            ui.label(custo_da_linha(linha, &dados.custos));
                            if botao::icone(ui, icones::TRASH, "Remover item") {
                                remover = Some(i);
                            }
                        });
                    });
                });
            });
        }
        if let Some(i) = remover {
            f.ficha.remove(i);
        }
        ui.horizontal(|ui| {
            if ui.button(format!("{} Adicionar item", icones::PLUS)).clicked() {
                f.ficha.push(LinhaFicha::default());
            }
            if ui
                .button(format!("{} Cadastrar ingrediente", icones::CARROT))
                .on_hover_text("Cadastra um insumo novo e já o coloca nesta ficha")
                .clicked()
            {
                f.novo_insumo = Some(FormularioInsumo::default());
            }
        });
        ui.separator();
        mostrar_preco(ui, f, &dados.custos);
    });
    if let Some(novo) = &mut f.novo_insumo {
        let desfecho = novo.mostrar(ui, c);
        if let Some(id) = concluir(&mut f.novo_insumo, desfecho) {
            // Entra na primeira linha sem item, ou em uma nova.
            let componente = Some(Componente::Insumo(id));
            match f.ficha.iter_mut().find(|l| l.componente.is_none()) {
                Some(linha) => linha.componente = componente,
                None => f.ficha.push(LinhaFicha { componente, ..LinhaFicha::default() }),
            }
            *mudou = true;
        }
    }
    if let Some(nova) = &mut f.nova_categoria {
        let desfecho = nova.mostrar(ui, c);
        if let Some(id) = concluir(&mut f.nova_categoria, desfecho) {
            f.categoria = Some(id);
            *mudou = true;
        }
    }
    match acao {
        Acao::Nada => true,
        Acao::Fechar => false,
        Acao::Salvar => {
            if f.ficha.iter().any(|l| l.componente.is_none() && !l.quantidade.vazio()) {
                c.avisos.alerta("Escolha o item de cada linha da ficha técnica.");
            }
            let Some(produto) = f.ler() else { return true };
            let resultado = c.app.salvar_produto(&produto);
            let salvou = c.avisos.conferir(resultado).is_some();
            if salvou {
                c.avisos.sucesso("Produto salvo.");
            }
            !salvou
        }
    }
}

fn mostrar_preco(ui: &mut Ui, f: &mut Formulario, custos: &TabelaDeCustos) {
    let simulado = Aplicacao::simular_produto(custos, f.rascunho());
    ui.columns(3, |col| {
        f.margem.mostrar(&mut col[0], "Margem desejada (%)");
        col[1].label(RichText::new("Preço de venda").size(13.0));
        col[1].radio_value(&mut f.preco_manual, false, "Usar o sugerido");
        col[1].radio_value(&mut f.preco_manual, true, "Definir outro");
        if f.preco_manual {
            f.preco.mostrar_dinheiro(&mut col[2], "Seu preço *");
        }
    });
    match simulado {
        Err(erro) => {
            ui.colored_label(tema::texto_erro(ui), erro.to_string());
        }
        Ok(p) if p.receita_incompleta => {
            let texto = "Receita incompleta: informe as quantidades para ver o custo e o preço sugerido.";
            lista::etiqueta(ui, texto, true);
            if !f.preco_manual {
                ui.weak("Para já vender, escolha \"Definir outro\" e digite o preço.");
            }
        }
        Ok(p) => {
            ui.horizontal(|ui| {
                ui.label(format!("Custo: {}", em_reais(p.custo)));
                ui.strong(format!("Preço sugerido: {}", p.preco_sugerido));
                if f.preco_manual {
                    ui.label("Margem real:");
                    mostrar_margem(ui, &p);
                }
            });
        }
    }
}

fn mostrar_revisao(ui: &mut Ui, c: &mut Contexto<'_>, p: &ProdutoCalculado) -> bool {
    let mut manter_preco = false;
    let titulo = format!("Revisar preço: {}", p.produto.nome_completo());
    let acao = formulario(ui.ctx(), &titulo, 440.0, "Usar preço sugerido", |ui| {
        ui.label(format!(
            "O custo passou de {} para {}.",
            em_reais(p.produto.custo_revisado),
            em_reais(p.custo)
        ));
        ui.label(format!("Preço atual: {}", p.produto.preco_venda));
        ui.horizontal(|ui| {
            ui.label("Margem com o preço atual:");
            mostrar_margem(ui, p);
        });
        ui.strong(format!("Preço sugerido: {}", p.preco_sugerido));
        ui.add_space(6.0);
        manter_preco = ui.button("Manter o preço atual").clicked();
    });
    let resultado = match acao {
        _ if manter_preco => c.app.manter_preco(p),
        Acao::Salvar => c.app.aplicar_preco_sugerido(p),
        Acao::Nada => return true,
        Acao::Fechar => return false,
    };
    if c.avisos.conferir(resultado).is_some() {
        c.avisos.sucesso("Preço revisado.");
    }
    false
}

/// Em vermelho quando o produto dá prejuízo ou rende bem menos que o desejado.
fn mostrar_margem(ui: &mut Ui, p: &ProdutoCalculado) {
    const TOLERANCIA: i64 = 500; // 5 pontos percentuais
    match p.margem_real {
        None => _ = ui.label("—"),
        Some(margem) => {
            let baixa = margem.centesimos() < p.produto.margem_desejada.centesimos() - TOLERANCIA
                || margem < Percentual::ZERO;
            if baixa {
                lista::etiqueta(ui, &margem.to_string(), true);
            } else {
                ui.label(margem.to_string());
            }
        }
    }
}

fn custo_da_linha(linha: &LinhaFicha, custos: &TabelaDeCustos) -> String {
    let calcular = || {
        let quantidade = Quantidade::ler(&linha.quantidade.texto, 1).ok()?;
        custos.custo_componente(linha.componente?).ok()?.total(quantidade).ok()
    };
    calcular().map_or_else(|| "—".to_owned(), |v| v.to_string())
}

fn unidade_do(componente: Componente, insumos: &[Insumo]) -> &'static str {
    match componente {
        Componente::Produto(_) => "un",
        Componente::Insumo(id) => {
            insumos.iter().find(|i| i.id == id).map_or("", |i| i.unidade.base().codigo())
        }
    }
}

fn em_reais(custo: CustoUnitario) -> Dinheiro {
    custo.preco_por(1).unwrap_or_default()
}

fn nome(categorias: &[CategoriaProduto], id: Id) -> &str {
    categorias.iter().find(|x| x.id == id).map_or("", |x| &x.nome)
}
