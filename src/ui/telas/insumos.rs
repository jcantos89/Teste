use std::collections::HashMap;

use chrono::NaiveDate;
use eframe::egui::Ui;
use egui_extras::Column;
use egui_phosphor::regular as icones;

use super::{Contexto, excluir_cadastro};
use crate::application::cadastros::{Cadastro, Lista};
use crate::domain::data;
use crate::domain::dinheiro::Dinheiro;
use crate::domain::insumo::{Compra, CompraItem, FormaPagamentoCompra, Fornecedor, Insumo};
use crate::domain::quantidade::{CustoUnitario, Quantidade, UnidadeExibicao};
use crate::domain::texto::combina;
use crate::domain::{Id, NOVO};
use crate::erro::Resultado;
use crate::ui::componentes::campo::Campo;
use crate::ui::componentes::janela::{Acao, confirmar, formulario};
use crate::ui::componentes::seletor::{SeletorComCriacao, filtro_categoria, seletor};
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
    Compra(FormularioCompra),
    Fornecedor(FormularioFornecedor),
    Excluir(Cadastro, Id, String),
    CancelarCompra(Compra),
}

struct FormularioInsumo {
    original: Option<Insumo>,
    nome: Campo,
    categoria: Option<Id>,
    seletor: SeletorComCriacao,
    unidade: UnidadeExibicao,
    por_caixa: Campo,
    custo: Campo,
    estoque: Campo,
    minimo: Campo,
    fornecedor: Option<Id>,
}

impl FormularioInsumo {
    fn novo(categoria: Option<Id>) -> Self {
        Self {
            original: None,
            nome: Campo::default(),
            categoria,
            seletor: SeletorComCriacao::default(),
            unidade: UnidadeExibicao::Quilo,
            por_caixa: Campo::novo("12"),
            custo: Campo::default(),
            estoque: Campo::default(),
            minimo: Campo::default(),
            fornecedor: None,
        }
    }

    fn de(i: &Insumo) -> Self {
        Self {
            nome: Campo::novo(&i.nome),
            unidade: i.unidade,
            por_caixa: Campo::novo(i.fator_conversao.to_string()),
            custo: Campo::dinheiro(preco(i)),
            minimo: Campo::novo(i.estoque_minimo.escrever(i.fator_conversao)),
            fornecedor: i.fornecedor_id,
            original: Some(i.clone()),
            ..Self::novo(Some(i.categoria_id))
        }
    }

    fn ler(&mut self) -> Option<Insumo> {
        let nome = self.nome.ler_obrigatorio();
        let fator = match self.unidade.fator_fixo() {
            Some(fator) => Some(fator),
            None => self.por_caixa.ler(|t| match t.trim().parse::<i64>() {
                Ok(n) if (1..=10_000).contains(&n) => Ok(n),
                _ => Err("Digite um número inteiro, como 12."),
            }),
        }?;
        let custo = self.custo.ler_opcional(|t| {
            let valor = t.parse::<Dinheiro>()?;
            CustoUnitario::de_preco(valor, fator).ok_or(crate::erro::ErroNumero::GrandeDemais)
        });
        let ler_quantidade = |campo: &mut Campo| {
            campo.ler_opcional(|t| Quantidade::ler(t, fator)).map(Option::unwrap_or_default)
        };
        let estoque = ler_quantidade(&mut self.estoque);
        let minimo = ler_quantidade(&mut self.minimo);
        // O campo mostra o custo arredondado; se não foi mexido, vale o exato.
        let inalterado = self
            .original
            .as_ref()
            .filter(|o| o.fator_conversao == fator && Campo::dinheiro(preco(o)).texto == self.custo.texto);
        let custo_medio = match inalterado {
            Some(original) => original.custo_medio,
            None => custo?.unwrap_or_default(),
        };
        Some(Insumo {
            id: self.original.as_ref().map_or(NOVO, |o| o.id),
            nome: nome?,
            categoria_id: self.categoria?,
            unidade: self.unidade,
            fator_conversao: fator,
            custo_medio,
            custo_ultima_compra: CustoUnitario::ZERO,
            estoque_atual: estoque?,
            estoque_minimo: minimo?,
            fornecedor_id: self.fornecedor,
            ativo: true,
        })
    }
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

#[derive(Default)]
struct FormularioFornecedor {
    id: Id,
    nome: Campo,
    telefone: Campo,
    observacoes: Campo,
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
                let categoria = dados.categorias.first().map(|(id, _)| *id);
                abrir = Some(Janela::Insumo(Box::new(FormularioInsumo::novo(categoria))));
            }
            if ui.button("Registrar compra").clicked() {
                abrir = Some(Janela::Compra(FormularioCompra::novo(c.app.hoje(), None)));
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
                lista::texto(linha, nome(&dados.categorias, i.categoria_id));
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
                        abrir = Some(Janela::Compra(FormularioCompra::novo(c.app.hoje(), Some(i))));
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
                abrir = Some(Janela::Compra(FormularioCompra::novo(hoje, None)));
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
                        abrir = Some(Janela::Fornecedor(FormularioFornecedor {
                            id: f.id,
                            nome: Campo::novo(&f.nome),
                            telefone: Campo::novo(&f.telefone),
                            observacoes: Campo::novo(&f.observacoes),
                        }));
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
            Janela::Insumo(f) => mostrar_insumo(ui, c, f, dados, &mut mudou),
            Janela::Compra(f) => mostrar_compra(ui, c, f, dados),
            Janela::Fornecedor(f) => mostrar_fornecedor(ui, c, f),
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

// As funções abaixo devolvem verdadeiro enquanto a janela deve continuar aberta.

fn mostrar_insumo(
    ui: &mut Ui,
    c: &mut Contexto<'_>,
    f: &mut FormularioInsumo,
    dados: &Dados,
    mudou: &mut bool,
) -> bool {
    let novo = f.original.is_none();
    let mut criar = None;
    let titulo = if novo { "Novo insumo" } else { "Editar insumo" };
    let acao = formulario(ui.ctx(), titulo, 540.0, "Salvar", |ui| {
        f.nome.mostrar(ui, "Nome *");
        ui.columns(2, |col| {
            criar = f.seletor.mostrar(&mut col[0], "Categoria", &mut f.categoria, &dados.categorias);
            let unidades: Vec<_> =
                UnidadeExibicao::TODOS.iter().map(|&u| (u, u.rotulo().to_owned())).collect();
            let mut unidade = Some(f.unidade);
            seletor(&mut col[1], "Unidade de compra", "unidade", &mut unidade, &unidades, "");
            f.unidade = unidade.unwrap_or(f.unidade);
        });
        if f.unidade.fator_fixo().is_none() {
            f.por_caixa.mostrar(ui, "Unidades em cada caixa *");
        }
        let un = f.unidade.codigo();
        ui.columns(if novo { 3 } else { 2 }, |col| {
            f.custo.mostrar_dinheiro(&mut col[0], &format!("Custo por {un}"));
            f.minimo.mostrar(&mut col[1], &format!("Avisar com menos de ({un})"));
            if novo {
                f.estoque.mostrar(&mut col[2], &format!("Estoque de hoje ({un})"));
            }
        });
        if !novo {
            ui.weak("O estoque muda pelas compras. O custo médio é recalculado a cada uma delas.");
        }
        seletor_fornecedor(ui, &mut f.fornecedor, dados);
    });
    if let Some(nome) = criar {
        let resultado = c.app.criar_item_da_lista(Lista::CategoriaInsumo, &nome);
        if let Some(id) = c.avisos.conferir(resultado) {
            f.categoria = Some(id);
        }
        *mudou = true;
    }
    match acao {
        Acao::Nada => true,
        Acao::Fechar => false,
        Acao::Salvar => {
            let Some(insumo) = f.ler() else { return true };
            let resultado = c.app.salvar_insumo(&insumo);
            let salvou = c.avisos.conferir(resultado).is_some();
            if salvou {
                c.avisos.sucesso("Insumo salvo.");
            }
            !salvou
        }
    }
}

fn mostrar_compra(ui: &mut Ui, c: &mut Contexto<'_>, f: &mut FormularioCompra, dados: &Dados) -> bool {
    let insumos: HashMap<Id, &Insumo> = dados.insumos.iter().map(|i| (i.id, i)).collect();
    let opcoes: Vec<(Id, String)> =
        dados.insumos.iter().filter(|i| i.ativo).map(|i| (i.id, i.nome.clone())).collect();
    let acao = formulario(ui.ctx(), "Registrar compra", 640.0, "Registrar compra", |ui| {
        ui.columns(2, |col| {
            f.data.mostrar_data(&mut col[0], "Data *");
            seletor_fornecedor(&mut col[1], &mut f.fornecedor, dados);
        });
        ui.separator();
        if opcoes.is_empty() {
            ui.label("Cadastre um insumo antes de registrar a compra.");
        }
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

fn mostrar_fornecedor(ui: &mut Ui, c: &mut Contexto<'_>, f: &mut FormularioFornecedor) -> bool {
    let titulo = if f.id == NOVO { "Novo fornecedor" } else { "Editar fornecedor" };
    let acao = formulario(ui.ctx(), titulo, 440.0, "Salvar", |ui| {
        f.nome.mostrar(ui, "Nome *");
        f.telefone.mostrar(ui, "Telefone");
        f.observacoes.mostrar_multilinha(ui, "Observações");
    });
    match acao {
        Acao::Nada => true,
        Acao::Fechar => false,
        Acao::Salvar => {
            let Some(nome) = f.nome.ler_obrigatorio() else { return true };
            let fornecedor = Fornecedor {
                id: f.id,
                nome,
                telefone: f.telefone.texto.clone(),
                observacoes: f.observacoes.texto.trim().to_owned(),
                ativo: true,
            };
            let resultado = c.app.salvar_fornecedor(&fornecedor);
            let salvou = c.avisos.conferir(resultado).is_some();
            if salvou {
                c.avisos.sucesso("Fornecedor salvo.");
            }
            !salvou
        }
    }
}

fn seletor_fornecedor(ui: &mut Ui, valor: &mut Option<Id>, dados: &Dados) {
    let atual = *valor;
    let mut opcoes: Vec<(Option<Id>, String)> = vec![(None, "Nenhum".to_owned())];
    opcoes.extend(
        dados
            .fornecedores
            .iter()
            .filter(|f| f.ativo || Some(f.id) == atual)
            .map(|f| (Some(f.id), f.nome.clone())),
    );
    let mut escolhido = Some(atual);
    seletor(ui, "Fornecedor", "fornecedor", &mut escolhido, &opcoes, "Nenhum");
    *valor = escolhido.flatten();
}

fn preco(i: &Insumo) -> Dinheiro {
    i.custo_medio.preco_por(i.fator_conversao).unwrap_or_default()
}

fn nome(categorias: &[(Id, String)], id: Id) -> &str {
    categorias.iter().find(|(c, _)| *c == id).map_or("", |(_, nome)| nome)
}
