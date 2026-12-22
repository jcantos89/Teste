//! Cadastros que também abrem por cima de outra janela, sem perder o que estava nela.
//!
//! Cada formulário busca as próprias listas, para funcionar em qualquer tela.

use eframe::egui::Ui;
use egui_phosphor::regular as icones;

use super::Contexto;
use crate::application::cadastros::Lista;
use crate::domain::dinheiro::Dinheiro;
use crate::domain::insumo::{Fornecedor, Insumo};
use crate::domain::produto::{CategoriaProduto, TipoProduto};
use crate::domain::quantidade::{CustoUnitario, Quantidade, UnidadeExibicao};
use crate::domain::{Id, NOVO};
use crate::ui::componentes::campo::Campo;
use crate::ui::componentes::janela::{Acao, formulario};
use crate::ui::componentes::seletor::{SeletorComCriacao, com_botao, seletor};

/// Como ficou a janela neste quadro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Desfecho {
    Aberta,
    Desistiu,
    Salvo(Id),
}

/// Fecha a janela de cima quando ela termina e devolve o id do que foi salvo.
pub(super) fn concluir<F>(janela: &mut Option<F>, desfecho: Desfecho) -> Option<Id> {
    if desfecho != Desfecho::Aberta {
        *janela = None;
    }
    match desfecho {
        Desfecho::Salvo(id) => Some(id),
        Desfecho::Aberta | Desfecho::Desistiu => None,
    }
}

/// Categorias de insumo e fornecedores.
type Listas = (Vec<(Id, String)>, Vec<Fornecedor>);

pub(super) struct FormularioInsumo {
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
    /// Lidas ao abrir e depois de criar uma categoria ou um fornecedor.
    listas: Option<Listas>,
    novo_fornecedor: Option<FormularioFornecedor>,
}

impl Default for FormularioInsumo {
    fn default() -> Self {
        Self {
            original: None,
            nome: Campo::default(),
            categoria: None,
            seletor: SeletorComCriacao::default(),
            unidade: UnidadeExibicao::Quilo,
            por_caixa: Campo::novo("12"),
            custo: Campo::default(),
            estoque: Campo::default(),
            minimo: Campo::default(),
            fornecedor: None,
            listas: None,
            novo_fornecedor: None,
        }
    }
}

impl FormularioInsumo {
    pub(super) fn de(i: &Insumo) -> Self {
        Self {
            nome: Campo::novo(&i.nome),
            categoria: Some(i.categoria_id),
            unidade: i.unidade,
            por_caixa: Campo::novo(i.fator_conversao.to_string()),
            custo: Campo::dinheiro(preco(i)),
            minimo: Campo::novo(i.estoque_minimo.escrever(i.fator_conversao)),
            fornecedor: i.fornecedor_id,
            original: Some(i.clone()),
            ..Self::default()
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

    pub(super) fn mostrar(&mut self, ui: &mut Ui, c: &mut Contexto<'_>) -> Desfecho {
        if self.listas.is_none() {
            let lidas =
                c.app.itens_da_lista(Lista::CategoriaInsumo).and_then(|x| Ok((x, c.app.fornecedores()?)));
            self.listas = Some(c.avisos.conferir(lidas).unwrap_or_default());
        }
        let Some((categorias, fornecedores)) = &self.listas else { return Desfecho::Aberta };
        self.categoria = self.categoria.or(categorias.first().map(|(id, _)| *id));
        let novo = self.original.is_none();
        let mut criar = None;
        let titulo = if novo { "Novo insumo" } else { "Editar insumo" };
        let acao = formulario(ui.ctx(), titulo, 540.0, "Salvar", |ui| {
            self.nome.mostrar(ui, "Nome *");
            ui.columns(2, |col| {
                criar = self.seletor.mostrar(&mut col[0], "Categoria", &mut self.categoria, categorias);
                let unidades: Vec<_> =
                    UnidadeExibicao::TODOS.iter().map(|&u| (u, u.rotulo().to_owned())).collect();
                let mut unidade = Some(self.unidade);
                seletor(&mut col[1], "Unidade de compra", "unidade", &mut unidade, &unidades, "");
                self.unidade = unidade.unwrap_or(self.unidade);
            });
            if self.unidade.fator_fixo().is_none() {
                self.por_caixa.mostrar(ui, "Unidades em cada caixa *");
            }
            let un = self.unidade.codigo();
            ui.columns(if novo { 3 } else { 2 }, |col| {
                self.custo.mostrar_dinheiro(&mut col[0], &format!("Custo por {un}"));
                self.minimo.mostrar(&mut col[1], &format!("Avisar com menos de ({un})"));
                if novo {
                    self.estoque.mostrar(&mut col[2], &format!("Estoque de hoje ({un})"));
                }
            });
            if !novo {
                ui.weak("O estoque muda pelas compras. O custo médio é recalculado a cada uma delas.");
            }
            if seletor_fornecedor(ui, &mut self.fornecedor, fornecedores) {
                self.novo_fornecedor = Some(FormularioFornecedor::default());
            }
        });
        if let Some(nome) = criar {
            let resultado = c.app.criar_item_da_lista(Lista::CategoriaInsumo, &nome);
            if let Some(id) = c.avisos.conferir(resultado) {
                self.categoria = Some(id);
            }
            self.listas = None;
        }
        if let Some(f) = &mut self.novo_fornecedor {
            let desfecho = f.mostrar(ui, c);
            if let Some(id) = concluir(&mut self.novo_fornecedor, desfecho) {
                self.fornecedor = Some(id);
                self.listas = None;
            }
        }
        match acao {
            Acao::Nada => Desfecho::Aberta,
            Acao::Fechar => Desfecho::Desistiu,
            Acao::Salvar => {
                let Some(insumo) = self.ler() else { return Desfecho::Aberta };
                let resultado = c.app.salvar_insumo(&insumo);
                let Some(id) = c.avisos.conferir(resultado) else { return Desfecho::Aberta };
                c.avisos.sucesso("Insumo salvo.");
                Desfecho::Salvo(id)
            }
        }
    }
}

#[derive(Default)]
pub(super) struct FormularioFornecedor {
    id: Id,
    nome: Campo,
    telefone: Campo,
    observacoes: Campo,
}

impl FormularioFornecedor {
    pub(super) fn de(f: &Fornecedor) -> Self {
        Self {
            id: f.id,
            nome: Campo::novo(&f.nome),
            telefone: Campo::novo(&f.telefone),
            observacoes: Campo::novo(&f.observacoes),
        }
    }

    pub(super) fn mostrar(&mut self, ui: &mut Ui, c: &mut Contexto<'_>) -> Desfecho {
        let titulo = if self.id == NOVO { "Novo fornecedor" } else { "Editar fornecedor" };
        let acao = formulario(ui.ctx(), titulo, 440.0, "Salvar", |ui| {
            self.nome.mostrar(ui, "Nome *");
            self.telefone.mostrar(ui, "Telefone");
            self.observacoes.mostrar_multilinha(ui, "Observações");
        });
        match acao {
            Acao::Nada => Desfecho::Aberta,
            Acao::Fechar => Desfecho::Desistiu,
            Acao::Salvar => {
                let Some(nome) = self.nome.ler_obrigatorio() else { return Desfecho::Aberta };
                let resultado = c.app.salvar_fornecedor(&Fornecedor {
                    id: self.id,
                    nome,
                    telefone: self.telefone.texto.clone(),
                    observacoes: self.observacoes.texto.trim().to_owned(),
                    ativo: true,
                });
                let Some(id) = c.avisos.conferir(resultado) else { return Desfecho::Aberta };
                c.avisos.sucesso("Fornecedor salvo.");
                Desfecho::Salvo(id)
            }
        }
    }
}

/// Verdadeiro quando o usuário pede para cadastrar outro.
pub(super) fn seletor_fornecedor(ui: &mut Ui, valor: &mut Option<Id>, fornecedores: &[Fornecedor]) -> bool {
    let atual = *valor;
    let mut opcoes: Vec<(Option<Id>, String)> = vec![(None, "Nenhum".to_owned())];
    opcoes.extend(
        fornecedores.iter().filter(|f| f.ativo || Some(f.id) == atual).map(|f| (Some(f.id), f.nome.clone())),
    );
    let mut escolhido = Some(atual);
    let criar = com_botao(ui, icones::PLUS, "Cadastrar fornecedor", |ui| {
        seletor(ui, "Fornecedor", "fornecedor", &mut escolhido, &opcoes, "Nenhum");
    });
    *valor = escolhido.flatten();
    criar
}

pub(super) struct FormularioCategoria {
    nome: Campo,
    tipo: TipoProduto,
    alcoolica: bool,
}

impl Default for FormularioCategoria {
    fn default() -> Self {
        Self { nome: Campo::default(), tipo: TipoProduto::Pizza, alcoolica: false }
    }
}

impl FormularioCategoria {
    pub(super) fn mostrar(&mut self, ui: &mut Ui, c: &mut Contexto<'_>) -> Desfecho {
        let acao = formulario(ui.ctx(), "Nova categoria de produto", 440.0, "Salvar", |ui| {
            self.nome.mostrar(ui, "Nome *");
            ui.horizontal_wrapped(|ui| {
                for &tipo in TipoProduto::TODOS {
                    ui.radio_value(&mut self.tipo, tipo, tipo.rotulo());
                }
            });
            if self.tipo == TipoProduto::Bebida {
                ui.checkbox(&mut self.alcoolica, "Bebida alcoólica");
            }
            ui.weak("Só as pizzas podem ser divididas em meio a meio.");
        });
        match acao {
            Acao::Nada => Desfecho::Aberta,
            Acao::Fechar => Desfecho::Desistiu,
            Acao::Salvar => {
                let Some(nome) = self.nome.ler_obrigatorio() else { return Desfecho::Aberta };
                let resultado = c.app.criar_categoria_produto(&CategoriaProduto {
                    id: NOVO,
                    nome,
                    tipo: self.tipo,
                    bebida_alcoolica: self.alcoolica && self.tipo == TipoProduto::Bebida,
                });
                c.avisos.conferir(resultado).map_or(Desfecho::Aberta, Desfecho::Salvo)
            }
        }
    }
}

pub(super) fn preco(i: &Insumo) -> Dinheiro {
    i.custo_medio.preco_por(i.fator_conversao).unwrap_or_default()
}
