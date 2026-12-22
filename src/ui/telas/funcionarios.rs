use eframe::egui::Ui;
use egui_extras::Column;
use egui_phosphor::regular as icones;

use super::{Contexto, excluir_cadastro};
use crate::application::cadastros::Cadastro;
use crate::domain::data;
use crate::domain::dinheiro::Dinheiro;
use crate::domain::funcionario::{Encargos, Funcionario, PagamentoFuncionario, Vinculo};
use crate::domain::percentual::Percentual;
use crate::domain::texto::combina;
use crate::domain::{Id, NOVO};
use crate::ui::componentes::campo::Campo;
use crate::ui::componentes::janela::{Acao, confirmar, consulta, formulario};
use crate::ui::componentes::{botao, lista};

#[derive(Default)]
pub struct Tela {
    dados: Option<Vec<Funcionario>>,
    busca: String,
    inativos: bool,
    aberta: Option<Janela>,
}

enum Janela {
    Cadastro(Formulario),
    Pagamento(FormularioPagamento),
    Historico { funcionario: Funcionario, pagamentos: Vec<PagamentoFuncionario> },
    ExcluirPagamento(PagamentoFuncionario),
    Encargos { fgts: Campo, inss: Campo, provisao: Campo },
    Excluir(Id, String),
}

struct Formulario {
    id: Id,
    nome: Campo,
    funcao: Campo,
    salario: Campo,
    admissao: Campo,
    vinculo: Vinculo,
}

struct FormularioPagamento {
    funcionario: Funcionario,
    encargos: Encargos,
    /// Último valor para o qual os encargos foram sugeridos.
    calculado: Option<Dinheiro>,
    valor: Campo,
    data: Campo,
    competencia: Campo,
    fgts: Campo,
    inss: Campo,
    provisao: Campo,
}

impl Formulario {
    fn novo() -> Self {
        Self {
            id: NOVO,
            nome: Campo::default(),
            funcao: Campo::default(),
            salario: Campo::default(),
            admissao: Campo::default(),
            vinculo: Vinculo::Clt,
        }
    }

    fn de(f: &Funcionario) -> Self {
        Self {
            id: f.id,
            nome: Campo::novo(&f.nome),
            funcao: Campo::novo(&f.funcao),
            salario: Campo::dinheiro_ou_vazio(f.salario_base),
            admissao: Campo::novo(f.data_admissao.map(data::escrever).unwrap_or_default()),
            vinculo: f.vinculo,
        }
    }

    fn ler(&mut self) -> Option<Funcionario> {
        let nome = self.nome.ler_obrigatorio();
        let salario_base = self.salario.ler_dinheiro_ou_zero();
        let data_admissao = self.admissao.ler_opcional(data::ler);
        Some(Funcionario {
            id: self.id,
            nome: nome?,
            funcao: self.funcao.texto.trim().to_owned(),
            salario_base: salario_base?,
            data_admissao: data_admissao?,
            vinculo: self.vinculo,
            ativo: true,
        })
    }
}

impl FormularioPagamento {
    /// Refaz os encargos quando o valor muda; depois disso o usuário pode ajustá-los.
    fn sugerir_encargos(&mut self) {
        let Ok(valor) = self.valor.texto.parse::<Dinheiro>() else { return };
        if self.calculado == Some(valor) {
            return;
        }
        self.calculado = Some(valor);
        if let Ok(v) = self.encargos.calcular(self.funcionario.vinculo, valor) {
            self.fgts = Campo::dinheiro(v.fgts);
            self.inss = Campo::dinheiro(v.inss_patronal);
            self.provisao = Campo::dinheiro(v.provisao_13);
        }
    }

    fn ler(&mut self) -> Option<PagamentoFuncionario> {
        let valor = self.valor.ler_dinheiro();
        let dia = self.data.ler(data::ler);
        // "11/2026" é lido como o dia 1º do mês.
        let competencia = self.competencia.ler(|t| data::ler(&format!("01/{}", t.trim())));
        let fgts = self.fgts.ler_dinheiro_ou_zero();
        let inss = self.inss.ler_dinheiro_ou_zero();
        let provisao = self.provisao.ler_dinheiro_ou_zero();
        Some(PagamentoFuncionario {
            id: NOVO,
            funcionario_id: self.funcionario.id,
            competencia: competencia?,
            data: dia?,
            valor: valor?,
            fgts: fgts?,
            inss_patronal: inss?,
            provisao_13: provisao?,
        })
    }
}

impl Tela {
    pub fn recarregar(&mut self) {
        self.dados = None;
    }

    pub fn mostrar(&mut self, ui: &mut Ui, c: &mut Contexto<'_>) {
        if self.dados.is_none() {
            let carregados = c.app.funcionarios();
            self.dados = Some(c.avisos.conferir(carregados).unwrap_or_default());
        }
        let Some(dados) = &self.dados else { return };
        let mut abrir = None;

        ui.horizontal(|ui| {
            if lista::botao_novo(ui, "Novo funcionário") {
                abrir = Some(Janela::Cadastro(Formulario::novo()));
            }
            lista::busca(ui, &mut self.busca, "Buscar por nome");
            ui.checkbox(&mut self.inativos, "Mostrar inativos");
            if ui.button("Encargos CLT").clicked() {
                let encargos = c.app.encargos();
                abrir = c.avisos.conferir(encargos).map(|e| Janela::Encargos {
                    fgts: Campo::percentual(e.fgts),
                    inss: Campo::percentual(e.inss_patronal),
                    provisao: Campo::percentual(e.provisao_13),
                });
            }
        });
        ui.add_space(6.0);

        let visiveis: Vec<&Funcionario> = dados
            .iter()
            .filter(|f| (f.ativo || self.inativos) && combina(&self.busca, &f.nome, ""))
            .collect();
        let vazio = if dados.is_empty() {
            "Nenhum funcionário ainda. Clique em \"Novo funcionário\" para começar."
        } else {
            "Nenhum funcionário encontrado."
        };
        let mut reativar = None;
        lista::tabela(
            ui,
            "funcionarios",
            &[
                ("Nome", Column::remainder().at_least(140.0).clip(true)),
                ("Função", Column::initial(130.0).clip(true)),
                ("Vínculo", Column::exact(90.0)),
                ("Salário", Column::exact(110.0)),
                ("Admissão", Column::exact(95.0)),
                ("", Column::exact(230.0)),
            ],
            visiveis.len(),
            vazio,
            |linha, i| {
                let f = visiveis[i];
                lista::texto(linha, &f.nome);
                lista::texto(linha, &f.funcao);
                lista::texto(linha, f.vinculo.rotulo());
                lista::texto(linha, f.salario_base.to_string());
                lista::texto(linha, f.data_admissao.map(data::escrever).unwrap_or_default());
                linha.col(|ui| {
                    if f.ativo && ui.button("Pagar").clicked() {
                        abrir = abrir_pagamento(c, f);
                    }
                    if botao::icone(ui, icones::CLOCK_COUNTER_CLOCKWISE, "Histórico de pagamentos") {
                        let pagamentos = c.app.pagamentos(f.id);
                        abrir = c
                            .avisos
                            .conferir(pagamentos)
                            .map(|pagamentos| Janela::Historico { funcionario: f.clone(), pagamentos });
                    }
                    if !f.ativo {
                        if ui.button("Reativar").clicked() {
                            reativar = Some(f.id);
                        }
                        return;
                    }
                    if botao::icone(ui, icones::PENCIL_SIMPLE, "Editar") {
                        abrir = Some(Janela::Cadastro(Formulario::de(f)));
                    }
                    if botao::icone(ui, icones::TRASH, "Excluir") {
                        abrir = Some(Janela::Excluir(f.id, f.nome.clone()));
                    }
                });
            },
        );
        if let Some(id) = reativar {
            let resultado = c.app.reativar(Cadastro::Funcionario, id);
            c.avisos.conferir(resultado);
            self.recarregar();
        }
        if abrir.is_some() {
            self.aberta = abrir;
        }
        self.mostrar_janela(ui, c);
    }

    fn mostrar_janela(&mut self, ui: &mut Ui, c: &mut Contexto<'_>) {
        let Some(mut janela) = self.aberta.take() else { return };
        let manter = match &mut janela {
            Janela::Cadastro(f) => mostrar_cadastro(ui, c, f),
            Janela::Pagamento(f) => mostrar_pagamento(ui, c, f),
            Janela::Encargos { fgts, inss, provisao } => mostrar_encargos(ui, c, fgts, inss, provisao),
            Janela::Historico { funcionario, pagamentos } => {
                let mut excluir = None;
                let fechar = consulta(ui.ctx(), &format!("Pagamentos: {}", funcionario.nome), 640.0, |ui| {
                    excluir = mostrar_historico(ui, pagamentos);
                });
                if let Some(pagamento) = excluir {
                    self.aberta = Some(Janela::ExcluirPagamento(pagamento));
                    return;
                }
                !fechar
            }
            Janela::ExcluirPagamento(p) => {
                let mensagem =
                    format!("O pagamento de {} em {} sairá das despesas.", p.valor, data::escrever(p.data));
                match confirmar(ui.ctx(), "Excluir pagamento?", &mensagem, "Excluir") {
                    None => true,
                    Some(sim) => {
                        if sim {
                            let resultado = c.app.excluir_pagamento(p);
                            if c.avisos.conferir(resultado).is_some() {
                                c.avisos.sucesso("Pagamento excluído.");
                            }
                        }
                        false
                    }
                }
            }
            Janela::Excluir(id, nome) => {
                let mensagem = format!("\"{nome}\" sairá da lista de funcionários.");
                match confirmar(ui.ctx(), "Excluir funcionário?", &mensagem, "Excluir") {
                    None => true,
                    Some(sim) => {
                        if sim {
                            excluir_cadastro(c, Cadastro::Funcionario, *id);
                        }
                        false
                    }
                }
            }
        };
        if manter {
            self.aberta = Some(janela);
        } else {
            self.recarregar();
        }
    }
}

fn abrir_pagamento(c: &mut Contexto<'_>, f: &Funcionario) -> Option<Janela> {
    let encargos = c.app.encargos();
    let encargos = c.avisos.conferir(encargos)?;
    let hoje = c.app.hoje();
    Some(Janela::Pagamento(FormularioPagamento {
        funcionario: f.clone(),
        encargos,
        calculado: None,
        valor: Campo::dinheiro_ou_vazio(f.salario_base),
        data: Campo::data(hoje),
        competencia: Campo::novo(hoje.format("%m/%Y").to_string()),
        fgts: Campo::default(),
        inss: Campo::default(),
        provisao: Campo::default(),
    }))
}

// As funções abaixo devolvem verdadeiro enquanto a janela deve continuar aberta.

fn mostrar_cadastro(ui: &mut Ui, c: &mut Contexto<'_>, f: &mut Formulario) -> bool {
    let titulo = if f.id == NOVO { "Novo funcionário" } else { "Editar funcionário" };
    let acao = formulario(ui.ctx(), titulo, 520.0, "Salvar", |ui| {
        f.nome.mostrar(ui, "Nome *");
        ui.columns(2, |col| {
            f.funcao.mostrar(&mut col[0], "Função");
            f.salario.mostrar_dinheiro(&mut col[1], "Salário base ou diária");
        });
        f.admissao.mostrar_data(ui, "Data de admissão");
        ui.horizontal(|ui| {
            for &v in Vinculo::TODOS {
                ui.radio_value(&mut f.vinculo, v, v.rotulo());
            }
        });
    });
    match acao {
        Acao::Nada => true,
        Acao::Fechar => false,
        Acao::Salvar => {
            let Some(funcionario) = f.ler() else { return true };
            let resultado = c.app.salvar_funcionario(&funcionario);
            let salvou = c.avisos.conferir(resultado).is_some();
            if salvou {
                c.avisos.sucesso("Funcionário salvo.");
            }
            !salvou
        }
    }
}

fn mostrar_pagamento(ui: &mut Ui, c: &mut Contexto<'_>, f: &mut FormularioPagamento) -> bool {
    f.sugerir_encargos();
    let clt = f.funcionario.vinculo == Vinculo::Clt;
    let titulo = format!("Pagar {}", f.funcionario.nome);
    let acao = formulario(ui.ctx(), &titulo, 520.0, "Registrar pagamento", |ui| {
        ui.columns(3, |col| {
            f.valor.mostrar_dinheiro(&mut col[0], "Valor pago *");
            f.data.mostrar_data(&mut col[1], "Data do pagamento *");
            f.competencia.mostrar(&mut col[2], "Mês de referência *");
        });
        if clt {
            ui.columns(3, |col| {
                f.fgts.mostrar_dinheiro(&mut col[0], "FGTS");
                f.inss.mostrar_dinheiro(&mut col[1], "INSS patronal");
                f.provisao.mostrar_dinheiro(&mut col[2], "Reserva para o 13º");
            });
            ui.weak("FGTS e INSS entram como despesa. A reserva do 13º é só informativa até ser paga.");
        }
    });
    match acao {
        Acao::Nada => true,
        Acao::Fechar => false,
        Acao::Salvar => {
            let Some(pagamento) = f.ler() else { return true };
            let resultado = c.app.registrar_pagamento(&pagamento);
            let salvou = c.avisos.conferir(resultado).is_some();
            if salvou {
                c.avisos.sucesso("Pagamento registrado.");
            }
            !salvou
        }
    }
}

fn mostrar_encargos(
    ui: &mut Ui,
    c: &mut Contexto<'_>,
    fgts: &mut Campo,
    inss: &mut Campo,
    provisao: &mut Campo,
) -> bool {
    let acao = formulario(ui.ctx(), "Encargos CLT", 420.0, "Salvar", |ui| {
        ui.label("Percentuais sugeridos ao pagar um funcionário CLT.");
        fgts.mostrar(ui, "FGTS (%)");
        inss.mostrar(ui, "INSS patronal (%)");
        provisao.mostrar(ui, "Reserva para o 13º (%)");
        ui.weak("No Simples Nacional (Anexo I), o INSS patronal já está no DAS. Confirme com seu contador.");
    });
    match acao {
        Acao::Nada => true,
        Acao::Fechar => false,
        Acao::Salvar => {
            let ler = |campo: &mut Campo| campo.ler(str::parse::<Percentual>);
            let (a, b, d) = (ler(fgts), ler(inss), ler(provisao));
            let (Some(fgts), Some(inss_patronal), Some(provisao_13)) = (a, b, d) else { return true };
            let resultado = c.app.salvar_encargos(Encargos { fgts, inss_patronal, provisao_13 });
            let salvou = c.avisos.conferir(resultado).is_some();
            if salvou {
                c.avisos.sucesso("Encargos salvos.");
            }
            !salvou
        }
    }
}

fn mostrar_historico(ui: &mut Ui, pagamentos: &[PagamentoFuncionario]) -> Option<PagamentoFuncionario> {
    if pagamentos.is_empty() {
        ui.label("Nenhum pagamento registrado.");
        return None;
    }
    let mut excluir = None;
    eframe::egui::Grid::new("pagamentos").num_columns(7).spacing([18.0, 8.0]).striped(true).show(ui, |ui| {
        for titulo in ["Referência", "Pago em", "Valor", "FGTS", "INSS", "Total", ""] {
            ui.strong(titulo);
        }
        ui.end_row();
        for p in pagamentos {
            ui.label(p.competencia.format("%m/%Y").to_string());
            ui.label(data::escrever(p.data));
            ui.label(p.valor.to_string());
            ui.label(p.fgts.to_string());
            ui.label(p.inss_patronal.to_string());
            ui.label(p.saida_de_caixa().to_string());
            if botao::icone(ui, icones::TRASH, "Excluir pagamento") {
                excluir = Some(p.clone());
            }
            ui.end_row();
        }
    });
    excluir
}
