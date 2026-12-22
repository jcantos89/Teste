use chrono::{Days, NaiveDate};
use eframe::egui::{Grid, ProgressBar, RichText, ScrollArea, Ui, vec2};
use egui_extras::Column;
use egui_phosphor::regular as icones;

use super::Contexto;
use crate::application::mei::{AnoMei, DadosMei};
use crate::domain::data;
use crate::domain::dinheiro::Dinheiro;
use crate::domain::imposto::{
    CodigoTributo, EstimativaImpostos, RegimeTributario, TributoConfig, aliquota_do_simples,
    faturamento_para_imposto, vendas_para_pagar,
};
use crate::domain::mei::{AtividadeMei, GuiaMei, LimiteMei, RegrasDoAno};
use crate::domain::percentual::Percentual;
use crate::erro::Resultado;
use crate::ui::componentes::campo::Campo;
use crate::ui::componentes::cartao::cartao;
use crate::ui::componentes::janela::{Acao, formulario};
use crate::ui::componentes::periodo::navegar_mes;
use crate::ui::componentes::{botao, lista};
use crate::ui::tema;

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Aba {
    #[default]
    Estimativa,
    Aliquotas,
    Simulador,
}

#[derive(Default)]
pub struct Tela {
    dados: Option<Dados>,
    mes: Option<NaiveDate>,
    aba: Aba,
    formulario: Option<Formulario>,
    alvo: Campo,
    percentual: Option<Campo>,
    so_daqui_em_diante: bool,
    mei: Option<CamposMei>,
}

struct Dados {
    regime: RegimeTributario,
    tributos: Vec<TributoConfig>,
    estimativa: EstimativaImpostos,
    faturamento_12_meses: Dinheiro,
    /// Dos últimos 90 dias, para o simulador.
    margem_bruta: Option<Percentual>,
    /// Só no regime MEI.
    limite_mei: Option<LimiteMei>,
}

struct CamposMei {
    atividade: AtividadeMei,
    abertura: Campo,
    vendido_fora: Campo,
    /// Salário mínimo deste ano e do próximo.
    anos: Vec<(AnoMei, Campo)>,
}

impl CamposMei {
    fn de(d: DadosMei) -> Self {
        Self {
            atividade: d.atividade,
            abertura: d.abertura.map(Campo::data).unwrap_or_default(),
            vendido_fora: Campo::dinheiro_ou_vazio(
                d.anos.first().map(|a| a.vendido_fora).unwrap_or_default(),
            ),
            anos: d.anos.into_iter().map(|a| (a, Campo::dinheiro(a.salario_minimo))).collect(),
        }
    }

    fn ler(&mut self) -> Option<DadosMei> {
        let abertura = self.abertura.ler_opcional(data::ler);
        let fora = self.vendido_fora.ler_dinheiro_ou_zero();
        let anos: Vec<Option<AnoMei>> = self
            .anos
            .iter_mut()
            .map(|(a, campo)| Some(AnoMei { salario_minimo: campo.ler_dinheiro()?, ..*a }))
            .collect();
        let mut anos = anos.into_iter().collect::<Option<Vec<_>>>()?;
        let fora = fora?;
        if let Some(atual) = anos.first_mut() {
            atual.vendido_fora = fora;
        }
        Some(DadosMei { atividade: self.atividade, abertura: abertura?, anos })
    }
}

struct Formulario {
    original: TributoConfig,
    aliquota: Campo,
    base: Campo,
    reducao: Campo,
    fixo: Campo,
    inicio: Campo,
    receita_12_meses: Campo,
    paga: bool,
    confirmado: bool,
}

impl Formulario {
    fn de(t: &TributoConfig, faturamento_12_meses: Dinheiro) -> Self {
        Self {
            aliquota: t.aliquota.map(Campo::percentual).unwrap_or_default(),
            base: Campo::percentual(t.base_percentual),
            reducao: Campo::percentual(t.reducao),
            fixo: Campo::dinheiro_ou_vazio(t.valor_fixo),
            inicio: Campo::data(t.vigencia_inicio),
            receita_12_meses: Campo::dinheiro_ou_vazio(faturamento_12_meses),
            paga: t.ativo,
            confirmado: t.confirmado,
            original: t.clone(),
        }
    }

    fn ler(&mut self) -> Option<TributoConfig> {
        let aliquota = self.aliquota.ler_opcional(str::parse);
        let base = self.base.ler(str::parse);
        let reducao = self.reducao.ler_opcional(str::parse);
        let fixo = self.fixo.ler_dinheiro_ou_zero();
        let inicio = self.inicio.ler(data::ler);
        Some(TributoConfig {
            aliquota: aliquota?,
            base_percentual: base?,
            reducao: reducao?.unwrap_or_default(),
            valor_fixo: fixo?,
            vigencia_inicio: inicio?,
            confirmado: self.confirmado,
            ativo: self.paga,
            ..self.original.clone()
        })
    }
}

impl Tela {
    pub fn recarregar(&mut self) {
        self.dados = None;
        self.percentual = None;
        self.so_daqui_em_diante = false;
        self.mei = None;
    }

    fn carregar(c: &Contexto<'_>, mes: NaiveDate) -> Resultado<Dados> {
        let hoje = c.app.hoje();
        Ok(Dados {
            limite_mei: match c.app.regime()? {
                RegimeTributario::Mei => Some(c.app.limite_mei()?),
                _ => None,
            },
            regime: c.app.regime()?,
            tributos: c.app.tributos()?,
            estimativa: c.app.impostos_do_mes(mes)?,
            faturamento_12_meses: c.app.faturamento_12_meses(hoje)?,
            margem_bruta: c.app.desempenho(hoje - Days::new(90), hoje)?.margem_bruta(),
        })
    }

    pub fn mostrar(&mut self, ui: &mut Ui, c: &mut Contexto<'_>) {
        let mes = *self.mes.get_or_insert(data::primeiro_dia_do_mes(c.app.hoje()));
        if self.dados.is_none() {
            let carregados = Self::carregar(c, mes);
            self.dados = c.avisos.conferir(carregados);
        }
        let Some(dados) = self.dados.take() else { return };
        lista::abas(
            ui,
            &mut self.aba,
            &[
                (Aba::Estimativa, "Estimativa do mês"),
                (Aba::Aliquotas, "Alíquotas"),
                (Aba::Simulador, "Simulador"),
            ],
        );
        let mut mudou = match self.aba {
            Aba::Estimativa => self.mostrar_estimativa(ui, &dados),
            Aba::Aliquotas => self.mostrar_aliquotas(ui, c, &dados),
            Aba::Simulador => {
                self.mostrar_simulador(ui, &dados);
                false
            }
        };
        mudou |= self.mostrar_formulario(ui, c);
        if mudou {
            self.recarregar();
        } else {
            self.dados = Some(dados);
        }
    }

    fn mostrar_estimativa(&mut self, ui: &mut Ui, dados: &Dados) -> bool {
        let e = &dados.estimativa;
        let mut mudou = false;
        ui.horizontal(|ui| {
            if let Some(mes) = &mut self.mes {
                mudou = navegar_mes(ui, mes);
            }
            ui.label(format!("•  {}", dados.regime.rotulo()));
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Total estimado:");
            ui.label(RichText::new(e.total.to_string()).size(20.0).strong());
            ui.label(format!("sobre um faturamento de {}", e.faturamento));
        });
        avisar_pendencias(ui, e);
        if let Some(limite) = &dados.limite_mei {
            mostrar_limite_mei(ui, limite);
        }
        ui.add_space(6.0);
        lista::tabela(
            ui,
            "estimativa",
            &[
                ("Tributo", Column::remainder().at_least(130.0)),
                ("Base de cálculo", Column::exact(130.0)),
                ("Alíquota", Column::exact(100.0)),
                ("Redução", Column::exact(90.0)),
                ("Valor fixo", Column::exact(110.0)),
                ("Estimativa", Column::exact(130.0)),
            ],
            e.linhas.len(),
            "Nenhum tributo vale para este mês.",
            |linha, i| {
                let l = &e.linhas[i];
                let t = &l.tributo;
                linha.col(|ui| {
                    // A CBS é nova: aparece em destaque, como o usuário pediu para acompanhar.
                    if t.codigo == CodigoTributo::Cbs {
                        lista::etiqueta(ui, t.codigo.rotulo(), false);
                    } else {
                        ui.label(t.codigo.rotulo());
                    }
                });
                lista::texto(linha, l.base.to_string());
                lista::texto(linha, t.aliquota.map(|a| a.to_string()).unwrap_or_default());
                lista::texto(linha, se_houver(t.reducao));
                lista::texto(linha, fixo(t));
                linha.col(|ui| match l.valor {
                    Some(valor) => {
                        ui.strong(valor.to_string());
                    }
                    None => lista::etiqueta(ui, "A informar", true),
                });
            },
        );
        mudou
    }

    fn mostrar_aliquotas(&mut self, ui: &mut Ui, c: &mut Contexto<'_>, dados: &Dados) -> bool {
        let mut regime = dados.regime;
        ui.horizontal(|ui| {
            ui.label("Como calcular:");
            for &opcao in RegimeTributario::TODOS {
                ui.radio_value(&mut regime, opcao, opcao.rotulo());
            }
        });
        ui.add_space(6.0);
        if regime != dados.regime {
            let resultado = c.app.salvar_regime(regime);
            if c.avisos.conferir(resultado).is_some() {
                c.avisos.sucesso(format!("Cálculo alterado para {}.", regime.rotulo()));
            }
            return true;
        }
        let hoje = c.app.hoje();
        if regime == RegimeTributario::PercentualUnico {
            if self.mostrar_percentual_unico(ui, c, dados) {
                return true;
            }
            // Com um percentual só, a tabela apenas repetiria o campo.
            if dados.tributos.len() == 1 {
                return false;
            }
        } else if regime == RegimeTributario::Mei {
            if self.mostrar_mei(ui, c, dados) {
                return true;
            }
            // O quadro já mostra a guia; a tabela só serve para o histórico de valores fixados.
            if dados.tributos.len() == 1 {
                return false;
            }
        } else {
            ui.weak("Os valores iniciais são só um ponto de partida. Confirme cada um com seu contador.");
            ui.add_space(6.0);
        }
        lista::tabela(
            ui,
            "aliquotas",
            &[
                ("Tributo", Column::remainder().at_least(120.0)),
                ("Alíquota", Column::exact(90.0)),
                ("Base", Column::exact(85.0)),
                ("Redução", Column::exact(85.0)),
                ("Valor fixo", Column::exact(100.0)),
                ("Vale", Column::exact(190.0)),
                ("Situação", Column::exact(110.0)),
                ("", Column::exact(50.0)),
            ],
            dados.tributos.len(),
            "",
            |linha, i| {
                let t = &dados.tributos[i];
                lista::texto(linha, t.codigo.rotulo());
                lista::texto(linha, t.aliquota.map(|a| a.to_string()).unwrap_or_default());
                lista::texto(linha, t.base_percentual.to_string());
                lista::texto(linha, se_houver(t.reducao));
                lista::texto(linha, fixo(t));
                lista::texto(linha, vigencia(t, hoje));
                linha.col(|ui| {
                    if !t.ativo {
                        ui.weak("Não pago");
                    } else if t.a_informar() {
                        lista::etiqueta(ui, "A informar", true);
                    } else if t.confirmado {
                        lista::etiqueta(ui, "Confirmada", false);
                    } else {
                        lista::etiqueta(ui, "A confirmar", true);
                    }
                });
                linha.col(|ui| {
                    if botao::icone(ui, icones::PENCIL_SIMPLE, "Editar") {
                        self.formulario = Some(Formulario::de(t, dados.faturamento_12_meses));
                    }
                });
            },
        );
        false
    }

    fn mostrar_percentual_unico(&mut self, ui: &mut Ui, c: &mut Contexto<'_>, dados: &Dados) -> bool {
        let mes = data::primeiro_dia_do_mes(c.app.hoje());
        let atual = dados.tributos.iter().find(|t| t.vigente_em(mes));
        let aliquota = atual.and_then(|t| t.aliquota);
        let campo =
            self.percentual.get_or_insert_with(|| aliquota.map(Campo::percentual).unwrap_or_default());
        let mut salvar = false;
        cartao(ui, "Quanto você paga de imposto", |ui| {
            ui.label("Informe quantos % do faturamento vão para impostos. Seu contador sabe esse número.");
            ui.allocate_ui(vec2(260.0, 0.0), |ui| {
                campo.mostrar(ui, "Percentual sobre o faturamento (%) *");
            });
            if let Ok(p) = campo.texto.parse::<Percentual>()
                && let Ok(exemplo) = p.aplicar(Dinheiro::de_centavos(100_000))
            {
                ui.label(format!("A cada R$ 1.000,00 vendidos, {exemplo} de imposto."));
            }
            if let Some(antiga) = aliquota.filter(|_| atual.is_some_and(|t| t.vigencia_inicio < mes)) {
                ui.checkbox(
                    &mut self.so_daqui_em_diante,
                    format!("Mudar só a partir deste mês (os anteriores continuam com {antiga})"),
                );
            }
            salvar = botao::principal(ui, "Salvar percentual").clicked();
        });
        let Some(novo) = salvar.then(|| campo.ler(str::parse)).flatten() else { return false };
        let resultado = c.app.salvar_percentual_unico(novo, self.so_daqui_em_diante);
        let salvou = c.avisos.conferir(resultado).is_some();
        if salvou {
            c.avisos.sucesso("Percentual salvo.");
        }
        salvou
    }

    fn mostrar_mei(&mut self, ui: &mut Ui, c: &mut Contexto<'_>, dados: &Dados) -> bool {
        if self.mei.is_none() {
            let lidos = c.app.dados_mei();
            self.mei = c.avisos.conferir(lidos).map(CamposMei::de);
        }
        let Some(campos) = &mut self.mei else { return false };
        let mut salvar = false;
        let mut fixar = false;
        let mut calcular = false;
        let atual = dados.tributos.last();
        let fixado = atual.filter(|t| !t.a_informar());
        cartao(ui, "Sua guia mensal (DAS-MEI)", |ui| {
            ui.horizontal(|ui| {
                ui.label("Atividade do CNPJ:");
                for &opcao in AtividadeMei::TODOS {
                    ui.radio_value(&mut campos.atividade, opcao, opcao.rotulo());
                }
            });
            let atividade = campos.atividade;
            ui.columns(4, |col| {
                for (coluna, (ano, campo)) in col.iter_mut().zip(&mut campos.anos) {
                    campo.mostrar_dinheiro(coluna, &format!("Salário mínimo de {} *", ano.ano));
                }
                campos.abertura.mostrar_data(&mut col[2], "Abertura do CNPJ");
                let ano = campos.anos.first().map_or(0, |(a, _)| a.ano);
                let rotulo = format!("Vendido fora daqui em {ano}");
                campos
                    .vendido_fora
                    .mostrar_dinheiro(&mut col[3], &rotulo)
                    .on_hover_text("Vendas deste ano que não estão no programa. Contam para o limite.");
            });
            tabela_mei(ui, &campos.anos, atividade);
            if let Some((a, _)) = campos.anos.iter().find(|(a, _)| !a.salario_oficial) {
                ui.weak(format!(
                    "O salário mínimo de {} é o último anunciado. Confira quando o decreto sair.",
                    a.ano
                ));
            }
            ui.weak("Empregado com carteira: a parte da empresa é 3% de INSS e 8% de FGTS. Ajuste em Funcionários.");
            if let Some(t) = fixado {
                let texto = format!("Vale o que você informou no lugar do cálculo: {}.", t.descricao());
                lista::etiqueta(ui, &texto, true);
            }
            ui.horizontal(|ui| {
                salvar = botao::principal(ui, "Salvar dados do MEI").clicked();
                fixar = ui.button("Usar outro valor de guia").clicked();
                calcular = fixado.is_some() && ui.button("Voltar ao valor calculado").clicked();
            });
        });
        if fixar && let Some(t) = atual {
            self.formulario = Some(Formulario::de(t, dados.faturamento_12_meses));
        }
        if calcular && let Some(t) = fixado {
            let resultado = c.app.salvar_tributo(&TributoConfig {
                aliquota: None,
                valor_fixo: Dinheiro::ZERO,
                confirmado: false,
                ..t.clone()
            });
            return c.avisos.conferir(resultado).is_some();
        }
        if !salvar {
            return false;
        }
        let Some(novos) = campos.ler() else { return false };
        let resultado = c.app.salvar_dados_mei(&novos);
        let salvou = c.avisos.conferir(resultado).is_some();
        if salvou {
            c.avisos.sucesso("Dados do MEI salvos.");
        }
        salvou
    }

    fn mostrar_simulador(&mut self, ui: &mut Ui, dados: &Dados) {
        ScrollArea::vertical().show(ui, |ui| {
            ui.allocate_ui(vec2(260.0, 0.0), |ui| self.alvo.mostrar_dinheiro(ui, "Valor do imposto"));
            let alvo = self.alvo.texto.parse::<Dinheiro>().ok().filter(|v| *v > Dinheiro::ZERO);
            let Some(alvo) = alvo else {
                ui.weak("Digite um valor para ver quanto precisa faturar.");
                return;
            };
            ui.add_space(8.0);
            cartao(ui, "Quanto vender para pagar esse valor?", |ui| {
                match dados.margem_bruta.and_then(|m| Some((m, vendas_para_pagar(alvo, m)?))) {
                    Some((margem, vendas)) => {
                        ui.label(RichText::new(vendas.to_string()).size(22.0).strong());
                        ui.label(format!(
                            "De cada R$ 100,00 vendidos, sobram {} depois dos ingredientes (média dos últimos 90 dias). \
                             Outras despesas não entram nesta conta.",
                            margem.aplicar(Dinheiro::de_centavos(10_000)).unwrap_or_default()
                        ));
                    }
                    None => {
                        ui.weak("Registre vendas de produtos com ficha técnica para ver esta conta.");
                    }
                }
            });
            cartao(ui, "Com que faturamento o imposto chega a esse valor?", |ui| {
                let vigentes: Vec<TributoConfig> =
                    dados.estimativa.linhas.iter().map(|l| l.tributo.clone()).collect();
                match faturamento_para_imposto(&vigentes, alvo) {
                    Some(faturamento) => {
                        ui.label(RichText::new(faturamento.to_string()).size(22.0).strong());
                        ui.label("Faturamento do mês em que a soma dos impostos cadastrados dá esse valor.");
                    }
                    None => {
                        ui.weak("Os impostos cadastrados não variam com o faturamento.");
                    }
                }
                avisar_pendencias(ui, &dados.estimativa);
            });
        });
    }

    fn mostrar_formulario(&mut self, ui: &mut Ui, c: &mut Contexto<'_>) -> bool {
        let Some(f) = &mut self.formulario else { return false };
        let titulo = format!("{}: {}", f.original.regime.rotulo(), f.original.codigo.rotulo());
        let acao = formulario(ui.ctx(), &titulo, 520.0, "Salvar", |ui| {
            let mut nao_paga = !f.paga;
            ui.checkbox(&mut nao_paga, "Não pago este tributo");
            f.paga = !nao_paga;
            ui.columns(2, |col| {
                f.aliquota.mostrar(&mut col[0], "Alíquota (%)");
                f.fixo.mostrar_dinheiro(&mut col[1], "Valor fixo por mês");
            });
            if f.original.regime == RegimeTributario::SimplesNacional {
                cartao(ui, "Calcular pela tabela do Simples (Anexo I)", |ui| {
                    f.receita_12_meses.mostrar_dinheiro(ui, "Faturamento dos últimos 12 meses");
                    let receita = f.receita_12_meses.texto.parse().unwrap_or_default();
                    match aliquota_do_simples(receita) {
                        Some(p) => {
                            if ui.button(format!("Usar {p}")).clicked() {
                                f.aliquota = Campo::percentual(p);
                            }
                        }
                        None => {
                            ui.weak("Informe um valor de até R$ 4,8 milhões.");
                        }
                    }
                });
            } else if f.original.regime != RegimeTributario::PercentualUnico {
                ui.columns(2, |col| {
                    f.base.mostrar(&mut col[0], "Base de cálculo (% do faturamento) *");
                    f.reducao.mostrar(&mut col[1], "Redução da alíquota (%)");
                });
            }
            f.inicio.mostrar_data(ui, "Vale a partir de *");
            ui.weak(
                "Mantenha a data para corrigir a alíquota. Se ela mudou, informe o mês da mudança: \
                 os meses anteriores continuam com a antiga.",
            );
            ui.checkbox(&mut f.confirmado, "Confirmei com meu contador");
        });
        match acao {
            Acao::Nada => return false,
            Acao::Fechar => {}
            Acao::Salvar => {
                let Some(tributo) = f.ler() else { return false };
                let resultado = c.app.salvar_tributo(&tributo);
                if c.avisos.conferir(resultado).is_none() {
                    return false;
                }
                c.avisos.sucesso("Alíquota salva.");
            }
        }
        self.formulario = None;
        acao == Acao::Salvar
    }
}

/// A guia item a item, com o limite do ano, lado a lado.
fn tabela_mei(ui: &mut Ui, anos: &[(AnoMei, Campo)], atividade: AtividadeMei) {
    let colunas: Vec<_> = anos
        .iter()
        .filter_map(|(a, campo)| {
            let salario = campo.texto.parse().unwrap_or(a.salario_minimo);
            Some((a.ano, RegrasDoAno::de(a.ano), GuiaMei::calcular(a.ano, atividade, salario).ok()?))
        })
        .collect();
    Grid::new("guia_mei").num_columns(colunas.len() + 1).spacing([40.0, 4.0]).show(ui, |ui| {
        ui.label("");
        for (ano, ..) in &colunas {
            ui.strong(ano.to_string());
        }
        ui.end_row();
        let mut linha = |rotulo: &str, valor: &dyn Fn(&RegrasDoAno, &GuiaMei) -> String, forte: bool| {
            ui.label(rotulo);
            for (_, regras, guia) in &colunas {
                let texto = RichText::new(valor(regras, guia));
                ui.label(if forte { texto.strong() } else { texto });
            }
            ui.end_row();
        };
        linha("INSS (5% do salário mínimo)", &|_, g| g.inss.to_string(), false);
        linha("ICMS", &|_, g| g.icms.to_string(), false);
        linha("ISS", &|_, g| g.iss.to_string(), false);
        linha("CBS e IBS", &|_, g| g.cbs_ibs.to_string(), false);
        linha("Guia de cada mês", &|_, g| g.total().to_string(), true);
        linha("Limite de faturamento no ano", &|r, _| r.limite.to_string(), false);
        linha("Empregados permitidos", &|r, _| format!("até {}", r.empregados), false);
    });
}

fn mostrar_limite_mei(ui: &mut Ui, l: &LimiteMei) {
    cartao(ui, &format!("Limite do MEI em {}", l.ano), |ui| {
        ui.label(format!("Faturado: {} de {} ({})", l.faturado, l.limite, l.usado()));
        let fracao = l.usado().centesimos() as f32 / 10_000.0;
        ui.add(ProgressBar::new(fracao.min(1.0)).desired_height(10.0).fill(tema::DESTAQUE));
        match l.aviso() {
            Some(aviso) => lista::etiqueta(ui, &format!("{} {aviso}", icones::WARNING), true),
            None => {
                if let Some(projecao) = l.projecao {
                    ui.weak(format!("No ritmo atual, o ano fecha em {projecao}."));
                }
            }
        }
    });
}

fn avisar_pendencias(ui: &mut Ui, e: &EstimativaImpostos) {
    if e.incompleta() {
        let texto = "O total está incompleto: há alíquotas a informar na aba Alíquotas.";
        lista::etiqueta(ui, &format!("{} {texto}", icones::WARNING), true);
    } else if e.a_confirmar() {
        ui.weak("Estimativa com alíquotas ainda não confirmadas com o contador.");
    }
}

fn se_houver(p: Percentual) -> String {
    if p == Percentual::ZERO { String::new() } else { p.to_string() }
}

fn fixo(t: &TributoConfig) -> String {
    if t.valor_fixo == Dinheiro::ZERO { String::new() } else { t.valor_fixo.to_string() }
}

fn vigencia(t: &TributoConfig, hoje: NaiveDate) -> String {
    match t.vigencia_fim {
        Some(fim) => format!("Até {}", data::escrever(fim)),
        None if t.vigencia_inicio > hoje => format!("A partir de {}", data::escrever(t.vigencia_inicio)),
        None => "Atualmente".to_owned(),
    }
}
