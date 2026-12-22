use eframe::egui::Ui;
use egui_extras::Column;
use egui_phosphor::regular as icones;

use super::Contexto;
use super::formularios::{FormularioInsumo, concluir};
use crate::domain::Id;
use crate::domain::dinheiro::Dinheiro;
use crate::domain::estoque::{LancamentoManual, LinhaExtrato, OrigemMovimento};
use crate::domain::insumo::Insumo;
use crate::domain::quantidade::Quantidade;
use crate::domain::texto::combina;
use crate::erro::Resultado;
use crate::ui::componentes::campo::Campo;
use crate::ui::componentes::janela::{Acao, formulario};
use crate::ui::componentes::periodo::Periodo;
use crate::ui::componentes::seletor::{com_botao, seletor};
use crate::ui::componentes::{botao, lista};

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Aba {
    #[default]
    Saldo,
    Movimentos,
}

#[derive(Default)]
pub struct Tela {
    dados: Option<Dados>,
    aba: Aba,
    busca: String,
    so_baixo: bool,
    insumo: Option<Id>,
    periodo: Option<Periodo>,
    formulario: Option<Formulario>,
}

#[derive(Default)]
struct Dados {
    insumos: Vec<Insumo>,
    extrato: Vec<LinhaExtrato>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tipo {
    Contagem,
    Perda,
    Saida,
}

struct Formulario {
    insumo: Option<Id>,
    tipo: Tipo,
    quantidade: Campo,
    motivo: Campo,
    novo_insumo: Option<FormularioInsumo>,
}

impl Formulario {
    fn novo(insumo: Option<Id>, tipo: Tipo) -> Self {
        Self { insumo, tipo, quantidade: Campo::default(), motivo: Campo::default(), novo_insumo: None }
    }
}

fn quantidade(i: &Insumo, q: Quantidade) -> String {
    format!("{} {}", q.escrever(i.fator_conversao), i.unidade.codigo())
}

impl Tela {
    pub fn recarregar(&mut self) {
        self.dados = None;
    }

    fn carregar(&mut self, c: &Contexto<'_>) -> Resultado<Dados> {
        let hoje = c.app.hoje();
        let (de, ate) = self.periodo.get_or_insert_with(|| Periodo::novo(hoje, hoje)).datas();
        Ok(Dados { insumos: c.app.insumos()?, extrato: c.app.extrato_do_estoque(self.insumo, de, ate)? })
    }

    pub fn mostrar(&mut self, ui: &mut Ui, c: &mut Contexto<'_>) {
        if self.dados.is_none() {
            let carregados = self.carregar(c);
            self.dados = Some(c.avisos.conferir(carregados).unwrap_or_default());
        }
        let Some(dados) = self.dados.take() else { return };
        lista::abas(
            ui,
            &mut self.aba,
            &[(Aba::Saldo, "Saldo atual"), (Aba::Movimentos, "Entradas e saídas")],
        );
        let mut mudou = match self.aba {
            Aba::Saldo => self.mostrar_saldo(ui, &dados),
            Aba::Movimentos => self.mostrar_movimentos(ui, c, &dados),
        };
        mudou |= self.mostrar_formulario(ui, c, &dados);
        if !mudou {
            self.dados = Some(dados);
        }
    }

    fn mostrar_saldo(&mut self, ui: &mut Ui, dados: &Dados) -> bool {
        ui.horizontal(|ui| {
            if lista::botao_novo(ui, "Novo lançamento") {
                self.formulario = Some(Formulario::novo(None, Tipo::Contagem));
            }
            lista::busca(ui, &mut self.busca, "Buscar por nome");
            ui.checkbox(&mut self.so_baixo, "Só estoque baixo");
        });
        let total: Dinheiro = dados.insumos.iter().filter(|i| i.ativo).map(Insumo::valor_em_estoque).sum();
        ui.horizontal(|ui| {
            ui.label("Valor em estoque:");
            ui.strong(total.to_string());
        });
        let visiveis: Vec<&Insumo> = dados
            .insumos
            .iter()
            .filter(|i| i.ativo && (!self.so_baixo || i.estoque_baixo()) && combina(&self.busca, &i.nome, ""))
            .collect();
        let vazio = if dados.insumos.is_empty() {
            "Cadastre seus insumos na tela Insumos para controlar o estoque."
        } else {
            "Nenhum insumo encontrado."
        };
        let mut ver = None;
        lista::tabela(
            ui,
            "estoque",
            &[
                ("Insumo", Column::remainder().at_least(140.0).clip(true)),
                ("Estoque", Column::exact(120.0)),
                ("Mínimo", Column::exact(100.0)),
                ("Valor", Column::exact(110.0)),
                ("Situação", Column::exact(120.0)),
                ("", Column::exact(230.0)),
            ],
            visiveis.len(),
            vazio,
            |linha, indice| {
                let i = visiveis[indice];
                lista::texto(linha, &i.nome);
                lista::texto(linha, quantidade(i, i.estoque_atual));
                lista::texto(linha, quantidade(i, i.estoque_minimo));
                lista::texto(linha, i.valor_em_estoque().to_string());
                linha.col(|ui| {
                    let (texto, alerta) = if i.estoque_atual < Quantidade::ZERO {
                        ("Conferir", true)
                    } else if i.estoque_baixo() {
                        ("Estoque baixo", true)
                    } else {
                        ("Normal", false)
                    };
                    lista::etiqueta(ui, texto, alerta);
                });
                linha.col(|ui| {
                    for (rotulo, tipo) in [("Contar", Tipo::Contagem), ("Perda", Tipo::Perda)] {
                        if ui.button(rotulo).clicked() {
                            self.formulario = Some(Formulario::novo(Some(i.id), tipo));
                        }
                    }
                    if botao::icone(ui, icones::CLOCK_COUNTER_CLOCKWISE, "Ver entradas e saídas") {
                        ver = Some(i.id);
                    }
                });
            },
        );
        if ver.is_some() {
            self.insumo = ver;
            self.aba = Aba::Movimentos;
        }
        ver.is_some()
    }

    fn mostrar_movimentos(&mut self, ui: &mut Ui, c: &Contexto<'_>, dados: &Dados) -> bool {
        let hoje = c.app.hoje();
        let mut mudou = self.periodo.get_or_insert_with(|| Periodo::novo(hoje, hoje)).mostrar(ui, hoje);
        let opcoes: Vec<(Option<Id>, String)> = std::iter::once((None, "Todos os insumos".to_owned()))
            .chain(dados.insumos.iter().map(|i| (Some(i.id), i.nome.clone())))
            .collect();
        ui.allocate_ui(eframe::egui::vec2(300.0, 0.0), |ui| {
            let mut escolhido = Some(self.insumo);
            seletor(ui, "Insumo", "insumo", &mut escolhido, &opcoes, "");
            mudou |= escolhido != Some(self.insumo);
            self.insumo = escolhido.flatten();
        });
        lista::tabela(
            ui,
            "movimentos",
            &[
                ("Data", Column::exact(130.0)),
                ("Insumo", Column::remainder().at_least(130.0).clip(true)),
                ("Tipo", Column::exact(75.0)),
                ("Quantidade", Column::exact(110.0)),
                ("Saldo", Column::exact(110.0)),
                ("Origem", Column::initial(220.0).clip(true)),
            ],
            dados.extrato.len(),
            "Nenhuma entrada ou saída neste período.",
            |linha, indice| {
                let LinhaExtrato { movimento: m, saldo } = &dados.extrato[indice];
                let insumo = dados.insumos.iter().find(|i| i.id == m.insumo_id);
                let escrever = |q| insumo.map(|i| quantidade(i, q)).unwrap_or_default();
                lista::texto(linha, m.data_hora.format("%d/%m/%Y %H:%M").to_string());
                lista::texto(linha, insumo.map_or("", |i| i.nome.as_str()));
                lista::texto(linha, m.tipo.rotulo());
                linha.col(|ui| {
                    let sinal = if m.quantidade > Quantidade::ZERO { "+" } else { "" };
                    let texto = format!("{sinal}{}", escrever(m.quantidade));
                    lista::etiqueta(ui, &texto, m.quantidade < Quantidade::ZERO);
                });
                lista::texto(linha, escrever(*saldo));
                let origem = match m.origem {
                    OrigemMovimento::Manual => String::new(),
                    OrigemMovimento::Venda(id) => format!("Venda nº {id}"),
                    OrigemMovimento::Compra(id) => format!("Compra nº {id}"),
                };
                let motivo = m.motivo.as_str();
                lista::texto(
                    linha,
                    match (origem.is_empty(), motivo.is_empty()) {
                        (false, false) => format!("{origem}: {motivo}"),
                        (true, _) => motivo.to_owned(),
                        (_, true) => origem,
                    },
                );
            },
        );
        mudou
    }

    fn mostrar_formulario(&mut self, ui: &mut Ui, c: &mut Contexto<'_>, dados: &Dados) -> bool {
        let Some(f) = &mut self.formulario else { return false };
        let opcoes: Vec<(Id, String)> =
            dados.insumos.iter().filter(|i| i.ativo).map(|i| (i.id, i.nome.clone())).collect();
        let acao = formulario(ui.ctx(), "Lançamento no estoque", 440.0, "Salvar", |ui| {
            if com_botao(ui, icones::PLUS, "Cadastrar insumo", |ui| {
                seletor(ui, "Insumo *", "insumo", &mut f.insumo, &opcoes, "Escolha");
            }) {
                f.novo_insumo = Some(FormularioInsumo::default());
            }
            ui.horizontal(|ui| {
                ui.radio_value(&mut f.tipo, Tipo::Contagem, "Contagem");
                ui.radio_value(&mut f.tipo, Tipo::Perda, "Perda");
                ui.radio_value(&mut f.tipo, Tipo::Saida, "Baixa manual");
            });
            let insumo = dados.insumos.iter().find(|i| Some(i.id) == f.insumo);
            let unidade = insumo.map_or("", |i| i.unidade.codigo());
            let (rotulo, ajuda) = match f.tipo {
                Tipo::Contagem => ("Quanto há de fato", "O sistema acerta a diferença."),
                Tipo::Perda => ("Quanto se perdeu", "Use para o que estragou, venceu ou caiu."),
                Tipo::Saida => ("Quanto saiu", "Use para consumo próprio ou teste de receita."),
            };
            f.quantidade.mostrar(ui, &format!("{rotulo} ({unidade}) *"));
            f.motivo.mostrar(ui, "Motivo");
            ui.weak(ajuda);
            if let Some(i) = insumo {
                ui.label(format!("O sistema tem agora: {}", quantidade(i, i.estoque_atual)));
            }
        });
        if let Some(novo) = &mut f.novo_insumo {
            let desfecho = novo.mostrar(ui, c);
            if let Some(id) = concluir(&mut f.novo_insumo, desfecho) {
                f.insumo = Some(id);
                return true;
            }
        }
        let mut feito = false;
        if acao == Acao::Salvar {
            let Some(i) = dados.insumos.iter().find(|i| Some(i.id) == f.insumo) else {
                c.avisos.alerta("Escolha o insumo.");
                return false;
            };
            let Some(q) = f.quantidade.ler(|t| Quantidade::ler(t, i.fator_conversao)) else { return false };
            let lancamento = match f.tipo {
                Tipo::Contagem => LancamentoManual::Contagem(q),
                Tipo::Perda => LancamentoManual::Perda(q),
                Tipo::Saida => LancamentoManual::Saida(q),
            };
            let resultado = c.app.lancar_no_estoque(i.id, lancamento, &f.motivo.texto);
            feito = c.avisos.conferir(resultado).is_some();
            if feito {
                c.avisos.sucesso("Estoque atualizado.");
            }
        }
        if feito || acao == Acao::Fechar {
            self.formulario = None;
        }
        feito
    }
}
