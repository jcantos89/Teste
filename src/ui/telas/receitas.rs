use chrono::NaiveDate;
use eframe::egui::Ui;
use egui_extras::Column;
use egui_phosphor::regular as icones;

use super::{Contexto, nome_na_lista};
use crate::application::cadastros::Lista;
use crate::domain::data;
use crate::domain::dinheiro::Dinheiro;
use crate::domain::financeiro::Lancamento;
use crate::domain::receita::ReceitaManual;
use crate::domain::texto::combina;
use crate::domain::{Id, NOVO};
use crate::erro::Resultado;
use crate::ui::componentes::campo::Campo;
use crate::ui::componentes::janela::{Acao, confirmar, formulario};
use crate::ui::componentes::periodo::navegar_mes;
use crate::ui::componentes::seletor::SeletorComCriacao;
use crate::ui::componentes::{botao, lista};

#[derive(Default)]
pub struct Tela {
    dados: Option<Dados>,
    mes: Option<NaiveDate>,
    busca: String,
    formulario: Option<Formulario>,
    excluir: Option<ReceitaManual>,
}

#[derive(Default)]
struct Dados {
    linhas: Vec<Linha>,
    vendas: Dinheiro,
    outras: Dinheiro,
    categorias: Vec<(Id, String)>,
}

/// As vendas aparecem somadas por dia; as receitas manuais, uma a uma.
enum Linha {
    Vendas(Lancamento),
    Manual(ReceitaManual),
}

impl Linha {
    fn data(&self) -> NaiveDate {
        match self {
            Self::Vendas(l) => l.data,
            Self::Manual(r) => r.data,
        }
    }

    fn descricao(&self) -> &str {
        match self {
            Self::Vendas(_) => "Vendas recebidas no dia",
            Self::Manual(r) => &r.descricao,
        }
    }
}

struct Formulario {
    id: Id,
    descricao: Campo,
    valor: Campo,
    data: Campo,
    observacoes: Campo,
    categoria: Option<Id>,
    seletor: SeletorComCriacao,
}

impl Formulario {
    fn novo(hoje: NaiveDate, categoria: Option<Id>) -> Self {
        Self {
            id: NOVO,
            descricao: Campo::default(),
            valor: Campo::default(),
            data: Campo::data(hoje),
            observacoes: Campo::default(),
            categoria,
            seletor: SeletorComCriacao::default(),
        }
    }

    fn de(r: &ReceitaManual) -> Self {
        Self {
            id: r.id,
            descricao: Campo::novo(&r.descricao),
            valor: Campo::dinheiro(r.valor),
            observacoes: Campo::novo(&r.observacoes),
            ..Self::novo(r.data, Some(r.categoria_id))
        }
    }

    fn ler(&mut self) -> Option<ReceitaManual> {
        let descricao = self.descricao.ler_obrigatorio();
        let valor = self.valor.ler_dinheiro();
        let data = self.data.ler(data::ler);
        Some(ReceitaManual {
            id: self.id,
            categoria_id: self.categoria?,
            data: data?,
            descricao: descricao?,
            valor: valor?,
            observacoes: self.observacoes.texto.trim().to_owned(),
        })
    }
}

impl Tela {
    pub fn recarregar(&mut self) {
        self.dados = None;
    }

    fn carregar(c: &Contexto<'_>, mes: NaiveDate) -> Resultado<Dados> {
        let caixa = c.app.caixa(mes, data::ultimo_dia_do_mes(mes))?;
        let vendas: Vec<Lancamento> =
            caixa.into_iter().filter(|l| l.entrada && l.categoria == "Vendas").collect();
        let manuais = c.app.receitas_do_mes(mes)?;
        let mut dados = Dados {
            vendas: vendas.iter().map(|l| l.valor).sum(),
            outras: manuais.iter().map(|r| r.valor).sum(),
            categorias: c.app.itens_da_lista(Lista::CategoriaReceita)?,
            linhas: vendas
                .into_iter()
                .map(Linha::Vendas)
                .chain(manuais.into_iter().map(Linha::Manual))
                .collect(),
        };
        dados.linhas.sort_by_key(|l| std::cmp::Reverse(l.data()));
        Ok(dados)
    }

    pub fn mostrar(&mut self, ui: &mut Ui, c: &mut Contexto<'_>) {
        let hoje = c.app.hoje();
        let mut mes = *self.mes.get_or_insert(data::primeiro_dia_do_mes(hoje));
        if self.dados.is_none() {
            let carregados = Self::carregar(c, mes);
            self.dados = Some(c.avisos.conferir(carregados).unwrap_or_default());
        }
        let Some(dados) = self.dados.take() else { return };
        let mut mudou = false;
        ui.horizontal(|ui| {
            if lista::botao_novo(ui, "Nova receita") {
                self.formulario = Some(Formulario::novo(hoje, dados.categorias.first().map(|(id, _)| *id)));
            }
            lista::busca(ui, &mut self.busca, "Buscar por descrição");
            mudou = navegar_mes(ui, &mut mes);
        });
        self.mes = Some(mes);
        ui.horizontal_wrapped(|ui| {
            ui.label("Total recebido:");
            ui.strong((dados.vendas + dados.outras).to_string());
            ui.label(format!("•  Vendas: {}  •  Outras receitas: {}", dados.vendas, dados.outras));
        });
        ui.add_space(6.0);

        let visiveis: Vec<&Linha> =
            dados.linhas.iter().filter(|l| combina(&self.busca, l.descricao(), "")).collect();
        lista::tabela(
            ui,
            "receitas",
            &[
                ("Data", Column::exact(100.0)),
                ("Descrição", Column::remainder().at_least(180.0).clip(true)),
                ("Categoria", Column::initial(150.0).clip(true)),
                ("Valor", Column::exact(130.0)),
                ("", Column::exact(90.0)),
            ],
            visiveis.len(),
            "Nenhuma receita neste mês. As vendas aparecem aqui sozinhas.",
            |linha, i| {
                let l = visiveis[i];
                lista::texto(linha, data::escrever(l.data()));
                lista::texto(linha, l.descricao());
                match l {
                    Linha::Vendas(v) => {
                        lista::texto(linha, &v.categoria);
                        lista::texto(linha, v.valor.to_string());
                        linha.col(|_| {});
                    }
                    Linha::Manual(r) => {
                        lista::texto(linha, nome_na_lista(&dados.categorias, r.categoria_id));
                        lista::texto(linha, r.valor.to_string());
                        linha.col(|ui| {
                            if botao::icone(ui, icones::PENCIL_SIMPLE, "Editar") {
                                self.formulario = Some(Formulario::de(r));
                            }
                            if botao::icone(ui, icones::TRASH, "Excluir") {
                                self.excluir = Some(r.clone());
                            }
                        });
                    }
                }
            },
        );
        mudou |= self.mostrar_formulario(ui, c, &dados);
        mudou |= self.confirmar_exclusao(ui, c);
        if !mudou {
            self.dados = Some(dados);
        }
    }

    fn mostrar_formulario(&mut self, ui: &mut Ui, c: &mut Contexto<'_>, dados: &Dados) -> bool {
        let Some(f) = &mut self.formulario else { return false };
        let titulo = if f.id == NOVO { "Nova receita" } else { "Editar receita" };
        let mut criar = None;
        let acao = formulario(ui.ctx(), titulo, 480.0, "Salvar", |ui| {
            ui.weak("Para eventos, encomendas e outros valores que não passaram pela tela de Vendas.");
            f.descricao.mostrar(ui, "Descrição *");
            ui.columns(2, |col| {
                f.valor.mostrar_dinheiro(&mut col[0], "Valor *");
                f.data.mostrar_data(&mut col[1], "Data em que recebeu *");
            });
            criar = f.seletor.mostrar(ui, "Categoria", &mut f.categoria, &dados.categorias);
            f.observacoes.mostrar_multilinha(ui, "Observações");
        });
        if let Some(nome) = criar {
            let resultado = c.app.criar_item_da_lista(Lista::CategoriaReceita, &nome);
            if let Some(id) = c.avisos.conferir(resultado) {
                f.categoria = Some(id);
                return true;
            }
        }
        match acao {
            Acao::Nada => return false,
            Acao::Fechar => {}
            Acao::Salvar => {
                let Some(receita) = f.ler() else { return false };
                let resultado = c.app.salvar_receita(&receita);
                if c.avisos.conferir(resultado).is_none() {
                    return false;
                }
                c.avisos.sucesso("Receita salva.");
            }
        }
        self.formulario = None;
        acao == Acao::Salvar
    }

    fn confirmar_exclusao(&mut self, ui: &mut Ui, c: &mut Contexto<'_>) -> bool {
        let Some(r) = &self.excluir else { return false };
        let mensagem = format!("\"{}\", de {}, sairá das receitas.", r.descricao, r.valor);
        let Some(sim) = confirmar(ui.ctx(), "Excluir receita?", &mensagem, "Excluir") else { return false };
        if sim {
            let resultado = c.app.excluir_receita(r);
            if c.avisos.conferir(resultado).is_some() {
                c.avisos.sucesso("Receita excluída.");
            }
        }
        self.excluir = None;
        sim
    }
}
