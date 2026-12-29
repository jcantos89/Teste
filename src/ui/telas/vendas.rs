use std::collections::HashMap;

use chrono::NaiveTime;
use eframe::egui::{
    self, Button, Key, KeyboardShortcut, Modifiers, Panel, RichText, ScrollArea, TextEdit, Ui,
};
use egui_extras::Column;
use egui_phosphor::regular as icones;

use super::formularios::Desfecho;
use super::impressao::{JanelaComanda, ao_finalizar};
use super::{Contexto, clientes};
use crate::application::vendas::{Cardapio, ItemPedido, Pedido};
use crate::domain::cliente::Cliente;
use crate::domain::data;
use crate::domain::dinheiro::Dinheiro;
use crate::domain::fidelidade::RegraFidelidade;
use crate::domain::texto::{combina, juntar};
use crate::domain::venda::{
    Canal, FiadoEmAberto, FormaPagamento, HistoricoCliente, RecebimentoFiado, RegraMeioAMeio, ResumoVendas,
    StatusVenda, Venda,
};
use crate::domain::{Id, NOVO};
use crate::erro::Resultado;
use crate::ui::componentes::campo::{Campo, inteiro};
use crate::ui::componentes::janela::{Acao, confirmar, consulta, formulario};
use crate::ui::componentes::periodo::Periodo;
use crate::ui::componentes::seletor::{com_botao, filtro_categoria, seletor};
use crate::ui::componentes::{botao, lista};

const MAXIMO_POR_ITEM: i64 = 9999;
const FINALIZAR: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Aba {
    #[default]
    Nova,
    Realizadas,
    Fiado,
}

#[derive(Default)]
pub struct Tela {
    dados: Option<Dados>,
    aba: Aba,
    busca: String,
    categoria: Option<Id>,
    /// Pedido em andamento; continua aqui ao visitar outra tela.
    rascunho: Rascunho,
    periodo: Option<Periodo>,
    aberta: Option<Janela>,
}

struct Dados {
    cardapio: Cardapio,
    clientes: Vec<Cliente>,
    historico: HashMap<Id, HistoricoCliente>,
    regra: RegraFidelidade,
    vendas: Vec<Venda>,
    resumo: ResumoVendas,
    fiados: Vec<FiadoEmAberto>,
}

impl Default for Dados {
    fn default() -> Self {
        Self {
            cardapio: Cardapio {
                produtos: Vec::new(),
                categorias: Vec::new(),
                regra: RegraMeioAMeio::MaiorPreco,
            },
            clientes: Vec::new(),
            historico: HashMap::new(),
            regra: RegraFidelidade::default(),
            vendas: Vec::new(),
            resumo: ResumoVendas::default(),
            fiados: Vec::new(),
        }
    }
}

enum Janela {
    Cliente(Box<clientes::Formulario>),
    Limpar,
    Detalhes(Venda),
    Cancelar(Venda, Campo),
    Receber(FiadoEmAberto, Recebimento),
    Comanda(Box<JanelaComanda>),
}

struct Recebimento {
    valor: Campo,
    data: Campo,
    forma: FormaPagamento,
}

struct Rascunho {
    itens: Vec<ItemPedido>,
    canal: Canal,
    cliente: Option<Id>,
    forma: FormaPagamento,
    desconto: Campo,
    taxa: Campo,
    outra_data: bool,
    data: Campo,
    hora: Campo,
}

impl Default for Rascunho {
    fn default() -> Self {
        Self {
            itens: Vec::new(),
            canal: Canal::Balcao,
            cliente: None,
            forma: FormaPagamento::Dinheiro,
            desconto: Campo::default(),
            taxa: Campo::default(),
            outra_data: false,
            data: Campo::default(),
            hora: Campo::default(),
        }
    }
}

impl Rascunho {
    fn adicionar(&mut self, produto: Id) {
        match self.itens.iter_mut().find(|i| i.sabores == [produto] && !i.brinde) {
            Some(item) => item.unidades += 1,
            None => self.itens.push(ItemPedido { sabores: vec![produto], unidades: 1, brinde: false }),
        }
    }

    /// Pedido como está agora; valores ainda incompletos contam como zero.
    fn pedido(&self) -> Pedido {
        let valor = |campo: &Campo| campo.texto.parse().unwrap_or_default();
        Pedido {
            data_hora: None,
            canal: self.canal,
            cliente_id: self.cliente,
            forma_pagamento: self.forma,
            desconto: valor(&self.desconto),
            taxa_entrega: valor(&self.taxa),
            itens: self.itens.clone(),
        }
    }

    /// Pedido para gravar; se algum campo estiver errado, mostra nele e devolve `None`.
    fn ler(&mut self) -> Option<Pedido> {
        let desconto = self.desconto.ler_dinheiro_ou_zero();
        let taxa = if self.canal == Canal::Delivery {
            self.taxa.ler_dinheiro_ou_zero()
        } else {
            Some(Dinheiro::ZERO)
        };
        let data_hora = if self.outra_data {
            let dia = self.data.ler(data::ler);
            let hora = self
                .hora
                .ler(|t| NaiveTime::parse_from_str(t.trim(), "%H:%M").map_err(|_| "Use o formato 19:30."));
            Some(dia?.and_time(hora?))
        } else {
            None
        };
        Some(Pedido { data_hora, desconto: desconto?, taxa_entrega: taxa?, ..self.pedido() })
    }
}

impl Tela {
    pub fn recarregar(&mut self) {
        self.dados = None;
    }

    fn carregar(&mut self, c: &Contexto<'_>) -> Resultado<Dados> {
        let hoje = c.app.hoje();
        let (de, ate) = self.periodo.get_or_insert_with(|| Periodo::novo(hoje, hoje)).datas();
        let vendas = c.app.vendas(de, ate)?;
        Ok(Dados {
            cardapio: c.app.cardapio()?,
            clientes: c.app.clientes()?,
            historico: c.app.historico_dos_clientes()?,
            regra: c.app.regra_de_fidelidade()?,
            resumo: ResumoVendas::de(&vendas),
            vendas,
            fiados: c.app.fiados_em_aberto()?,
        })
    }

    pub fn mostrar(&mut self, ui: &mut Ui, c: &mut Contexto<'_>) {
        if self.dados.is_none() {
            let carregados = self.carregar(c);
            self.dados = Some(c.avisos.conferir(carregados).unwrap_or_default());
        }
        // Retirados daqui enquanto a tela muda o resto do estado; voltam no fim se ainda valem.
        let Some(dados) = self.dados.take() else { return };
        let mut mudou = false;
        lista::abas(
            ui,
            &mut self.aba,
            &[(Aba::Nova, "Nova venda"), (Aba::Realizadas, "Vendas realizadas"), (Aba::Fiado, "Fiado")],
        );
        match self.aba {
            Aba::Nova => mudou |= self.mostrar_nova(ui, c, &dados),
            Aba::Realizadas => mudou |= self.mostrar_realizadas(ui, c, &dados),
            Aba::Fiado => self.mostrar_fiado(ui, c, &dados),
        }
        mudou |= self.mostrar_janela(ui, c, &dados);
        if !mudou {
            self.dados = Some(dados);
        }
    }

    fn mostrar_nova(&mut self, ui: &mut Ui, c: &mut Contexto<'_>, dados: &Dados) -> bool {
        let mut finalizar = false;
        let fundo = egui::Frame::new().fill(ui.visuals().faint_bg_color).corner_radius(10).inner_margin(14);
        Panel::right("pedido")
            .exact_size(350.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(fundo)
            .show(ui, |ui| {
                Panel::bottom("total").show_separator_line(false).frame(egui::Frame::new()).show(ui, |ui| {
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Total").size(18.0));
                        let total = dados.cardapio.total(&self.rascunho.pedido()).unwrap_or_default();
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new(total.to_string()).size(24.0).strong());
                        });
                    });
                    ui.horizontal(|ui| {
                        ui.add_enabled_ui(!self.rascunho.itens.is_empty(), |ui| {
                            finalizar =
                                botao::principal(ui, "Finalizar venda").on_hover_text("Ctrl+S").clicked();
                            if ui.button("Limpar").clicked() {
                                self.aberta = Some(Janela::Limpar);
                            }
                        });
                    });
                });
                ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    ui.set_width(310.0);
                    self.mostrar_itens(ui, dados);
                    self.mostrar_opcoes(ui, c, dados);
                });
            });
        let area = ui.available_width() - 12.0;
        ui.allocate_ui(egui::vec2(area, ui.available_height()), |ui| self.mostrar_produtos(ui, dados));

        let livre = ui.ctx().memory(|m| m.top_modal_layer().is_none());
        finalizar |= livre && ui.input_mut(|i| i.consume_shortcut(&FINALIZAR));
        finalizar && self.finalizar(c)
    }

    fn mostrar_produtos(&mut self, ui: &mut Ui, dados: &Dados) {
        let mut adicionar = None;
        let mut enter = false;
        ui.horizontal_wrapped(|ui| {
            let campo = ui
                .add(TextEdit::singleline(&mut self.busca).hint_text("Buscar produto").desired_width(200.0))
                .on_hover_text("Ctrl+F. Enter adiciona o primeiro da lista.");
            enter = campo.lost_focus()
                && ui.input(|i| i.key_pressed(Key::Enter))
                && !self.busca.trim().is_empty();
            if enter || lista::pediu_busca(ui) {
                campo.request_focus();
            }
            let categorias = &dados.cardapio.categorias;
            filtro_categoria(ui, &mut self.categoria, categorias.iter().map(|x| (x.id, x.nome.as_str())));
        });
        ui.add_space(4.0);
        let visiveis: Vec<_> = dados
            .cardapio
            .produtos
            .iter()
            .map(|p| &p.produto)
            .filter(|p| p.ativo)
            .filter(|p| self.categoria.is_none_or(|id| id == p.categoria_id))
            .filter(|p| combina(&self.busca, &p.nome_completo(), ""))
            .collect();
        if enter {
            adicionar = visiveis.first().map(|p| p.id);
        }
        if visiveis.is_empty() {
            ui.weak(if dados.cardapio.produtos.is_empty() {
                "Cadastre seus produtos na tela Produtos para começar a vender."
            } else {
                "Nenhum produto encontrado."
            });
        }
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for p in visiveis {
                    let preco = match p.preco_venda {
                        Dinheiro::ZERO => "Sem preço".to_owned(),
                        preco => preco.to_string(),
                    };
                    let texto = format!("{}\n{preco}", p.nome_completo());
                    if ui.add_sized([166.0, 72.0], Button::new(texto).wrap()).clicked() {
                        adicionar = Some(p.id);
                    }
                }
            });
        });
        if let Some(id) = adicionar {
            self.rascunho.adicionar(id);
            if enter {
                self.busca.clear();
            }
        }
    }

    fn mostrar_itens(&mut self, ui: &mut Ui, dados: &Dados) {
        ui.label(RichText::new("Pedido").size(18.0).strong());
        if self.rascunho.itens.is_empty() {
            ui.weak("Clique nos produtos para adicioná-los.");
        }
        let mut remover = None;
        for (indice, item) in self.rascunho.itens.iter_mut().enumerate() {
            ui.push_id(indice, |ui| {
                let montado = dados.cardapio.montar_item(item);
                match &montado {
                    Ok(m) => ui.add(egui::Label::new(&m.descricao).wrap()),
                    Err(erro) => ui.scope(|ui| lista::etiqueta(ui, &erro.to_string(), true)).response,
                };
                ui.horizontal(|ui| {
                    if botao::icone(ui, icones::MINUS, "Diminuir") {
                        item.unidades -= 1;
                        if item.unidades <= 0 {
                            remover = Some(indice);
                        }
                    }
                    inteiro(ui, "Quantidade", &mut item.unidades, MAXIMO_POR_ITEM);
                    if botao::icone(ui, icones::PLUS, "Aumentar") {
                        item.unidades = (item.unidades + 1).min(MAXIMO_POR_ITEM);
                    }
                    if botao::icone(ui, icones::TRASH, "Tirar do pedido") {
                        remover = Some(indice);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let valor = montado.and_then(|m| Ok(m.preco_unitario.vezes(m.quantidade)?));
                        ui.label(valor.unwrap_or_default().to_string());
                    });
                });
                let sabores: Vec<_> = dados
                    .cardapio
                    .sabores_possiveis(item)
                    .iter()
                    .map(|p| (p.produto.id, p.produto.nome.clone()))
                    .collect();
                if !sabores.is_empty() {
                    let mut novo = None;
                    seletor(ui, "Dividir com outro sabor", "sabor", &mut novo, &sabores, "Escolha o sabor");
                    item.sabores.extend(novo);
                }
            });
            ui.separator();
        }
        if let Some(indice) = remover {
            self.rascunho.itens.remove(indice);
        }
    }

    fn mostrar_opcoes(&mut self, ui: &mut Ui, c: &Contexto<'_>, dados: &Dados) {
        let r = &mut self.rascunho;
        ui.horizontal(|ui| {
            for &canal in Canal::TODOS {
                ui.radio_value(&mut r.canal, canal, canal.rotulo());
            }
        });
        let opcoes: Vec<(Option<Id>, String)> = std::iter::once((None, "Sem cliente".to_owned()))
            .chain(dados.clientes.iter().filter(|x| x.ativo).map(|x| {
                let selo = if fidelidade(dados, x).is_some() { icones::SEAL_CHECK } else { "" };
                (Some(x.id), format!("{} {} {selo}", x.nome, x.telefone).trim_end().to_owned())
            }))
            .collect();
        let mut escolhido = Some(r.cliente);
        if com_botao(ui, icones::USER_PLUS, "Cadastrar cliente", |ui| {
            seletor(ui, "Cliente", "cliente", &mut escolhido, &opcoes, "Sem cliente");
        }) {
            self.aberta = Some(Janela::Cliente(Box::default()));
        }
        r.cliente = escolhido.flatten();
        let cliente = dados.clientes.iter().find(|x| Some(x.id) == r.cliente);
        if let Some(x) = cliente
            && let Some(merece) = fidelidade(dados, x)
        {
            mostrar_fidelidade(ui, dados, x, merece, &mut r.itens);
        }
        if r.canal == Canal::Delivery
            && let Some(x) = cliente
        {
            let endereco = juntar([x.endereco.as_str(), x.bairro.as_str()]);
            ui.weak(if endereco.is_empty() { "Cliente sem endereço cadastrado." } else { &endereco });
        }
        ui.label(RichText::new("Pagamento").size(13.0));
        ui.horizontal_wrapped(|ui| {
            for &forma in FormaPagamento::TODOS {
                ui.radio_value(&mut r.forma, forma, forma.rotulo());
            }
        });
        ui.columns(2, |col| {
            r.desconto.mostrar_dinheiro(&mut col[0], "Desconto");
            if r.canal == Canal::Delivery {
                r.taxa.mostrar_dinheiro(&mut col[1], "Taxa de entrega");
            }
        });
        if ui.checkbox(&mut r.outra_data, "Lançar em outra data").changed() && r.outra_data {
            r.data = Campo::data(c.app.hoje());
            r.hora = Campo::novo("19:00");
        }
        if r.outra_data {
            ui.columns(2, |col| {
                r.data.mostrar_data(&mut col[0], "Data da venda");
                r.hora.mostrar(&mut col[1], "Hora");
            });
        }
    }

    fn finalizar(&mut self, c: &mut Contexto<'_>) -> bool {
        let Some(pedido) = self.rascunho.ler() else {
            c.avisos.alerta("Confira os campos marcados no pedido.");
            return false;
        };
        let resultado = c.app.registrar_venda(&pedido);
        let Some(venda) = c.avisos.conferir(resultado) else { return false };
        c.avisos.sucesso(format!("Venda nº {} registrada: {}.", venda.id, venda.total));
        if !venda.estoque_baixo.is_empty() {
            c.avisos.alerta(format!("Estoque baixo: {}.", venda.estoque_baixo.join(", ")));
        }
        // Venda antiga, lançada depois: a cozinha já a fez.
        if !self.rascunho.outra_data {
            self.aberta = ao_finalizar(c, venda.id).map(|j| Janela::Comanda(Box::new(j)));
        }
        self.rascunho = Rascunho::default();
        true
    }

    fn mostrar_realizadas(&mut self, ui: &mut Ui, c: &mut Contexto<'_>, dados: &Dados) -> bool {
        let hoje = c.app.hoje();
        let mudou = self.periodo.get_or_insert_with(|| Periodo::novo(hoje, hoje)).mostrar(ui, hoje);
        let r = &dados.resumo;
        ui.horizontal_wrapped(|ui| {
            ui.label("Total:");
            ui.strong(r.total.to_string());
            ui.label(format!("•  {}  •  Ticket médio: {}", quantas(r.quantidade), r.ticket_medio));
        });
        let campeoes: Vec<String> = r
            .mais_vendidos
            .iter()
            .take(3)
            .filter_map(|(id, q)| {
                Some(format!("{} ({})", dados.cardapio.produto(*id)?.produto.nome_completo(), q.escrever(1)))
            })
            .collect();
        if !campeoes.is_empty() {
            ui.label(format!("Mais vendidos: {}", campeoes.join(", ")));
        }
        tabela_de_vendas(
            ui,
            &dados.vendas,
            |id| nome_do_cliente(dados, id),
            |ui, venda| {
                if botao::icone(ui, icones::EYE, "Ver detalhes") {
                    self.aberta = Some(Janela::Detalhes(venda.clone()));
                }
                if !venda.cancelada() && botao::icone(ui, icones::PRINTER, "Imprimir comanda") {
                    self.aberta = JanelaComanda::nova(c, venda.id).map(|j| Janela::Comanda(Box::new(j)));
                }
                if !venda.cancelada() && botao::icone(ui, icones::PROHIBIT, "Cancelar venda") {
                    self.aberta = Some(Janela::Cancelar(venda.clone(), Campo::default()));
                }
            },
        );
        mudou
    }

    fn mostrar_fiado(&mut self, ui: &mut Ui, c: &Contexto<'_>, dados: &Dados) {
        let total: Dinheiro = dados.fiados.iter().map(FiadoEmAberto::saldo).sum();
        ui.horizontal(|ui| {
            ui.label("Total a receber:");
            ui.strong(total.to_string());
        });
        lista::tabela(
            ui,
            "fiado",
            &[
                ("Data", Column::exact(90.0)),
                ("Cliente", Column::remainder().at_least(140.0).clip(true)),
                ("Telefone", Column::exact(130.0)),
                ("Venda", Column::exact(100.0)),
                ("Já pagou", Column::exact(100.0)),
                ("Falta", Column::exact(100.0)),
                ("", Column::exact(100.0)),
            ],
            dados.fiados.len(),
            "Nenhum fiado em aberto.",
            |linha, i| {
                let f = &dados.fiados[i];
                let cliente = dados.clientes.iter().find(|x| Some(x.id) == f.venda.cliente_id);
                lista::texto(linha, data::escrever(f.venda.data_hora.date()));
                lista::texto(linha, cliente.map_or("", |x| x.nome.as_str()));
                lista::texto(linha, cliente.map_or("", |x| x.telefone.as_str()));
                lista::texto(linha, f.venda.total.to_string());
                lista::texto(linha, f.recebido.to_string());
                lista::texto(linha, f.saldo().to_string());
                linha.col(|ui| {
                    if ui.button("Receber").clicked() {
                        let recebimento = Recebimento {
                            valor: Campo::dinheiro(f.saldo()),
                            data: Campo::data(c.app.hoje()),
                            forma: FormaPagamento::Pix,
                        };
                        self.aberta = Some(Janela::Receber(f.clone(), recebimento));
                    }
                });
            },
        );
    }

    /// Verdadeiro quando os dados precisam ser lidos de novo.
    fn mostrar_janela(&mut self, ui: &mut Ui, c: &mut Contexto<'_>, dados: &Dados) -> bool {
        let Some(janela) = &mut self.aberta else { return false };
        let (fechar, mudou) = match janela {
            Janela::Cliente(f) => {
                let desfecho = f.mostrar(ui, c);
                if let Desfecho::Salvo(id) = desfecho {
                    self.rascunho.cliente = Some(id);
                }
                (desfecho != Desfecho::Aberta, matches!(desfecho, Desfecho::Salvo(_)))
            }
            Janela::Comanda(j) => (j.mostrar(ui, c), false),
            Janela::Limpar => {
                match confirmar(
                    ui.ctx(),
                    "Limpar o pedido?",
                    "Os produtos escolhidos serão retirados.",
                    "Limpar",
                ) {
                    None => (false, false),
                    Some(sim) => {
                        if sim {
                            self.rascunho = Rascunho::default();
                        }
                        (true, false)
                    }
                }
            }
            Janela::Detalhes(venda) => {
                let fechar = consulta(ui.ctx(), &format!("Venda nº {}", venda.id), 480.0, |ui| {
                    detalhes(ui, venda, &nome_do_cliente(dados, venda.cliente_id));
                });
                (fechar, false)
            }
            Janela::Cancelar(venda, motivo) => {
                let titulo = format!("Cancelar a venda nº {}?", venda.id);
                let acao = formulario(ui.ctx(), &titulo, 420.0, "Cancelar venda", |ui| {
                    ui.label(format!(
                        "A venda de {} sairá do faturamento e os ingredientes voltarão ao estoque.",
                        venda.total
                    ));
                    motivo.mostrar(ui, "Motivo *");
                });
                let mut feito = false;
                if acao == Acao::Salvar
                    && let Some(motivo) = motivo.ler_obrigatorio()
                {
                    let resultado = c.app.cancelar_venda(venda.id, &motivo);
                    feito = c.avisos.conferir(resultado).is_some();
                    if feito {
                        c.avisos.sucesso("Venda cancelada.");
                    }
                }
                (acao == Acao::Fechar || feito, feito)
            }
            Janela::Receber(f, r) => {
                let nome = nome_do_cliente(dados, f.venda.cliente_id);
                let acao = formulario(ui.ctx(), &format!("Receber de {nome}"), 420.0, "Registrar", |ui| {
                    ui.label(format!("Falta receber {}.", f.saldo()));
                    ui.columns(2, |col| {
                        r.valor.mostrar_dinheiro(&mut col[0], "Valor recebido *");
                        r.data.mostrar_data(&mut col[1], "Data *");
                    });
                    ui.horizontal_wrapped(|ui| {
                        for &forma in FormaPagamento::TODOS.iter().filter(|f| **f != FormaPagamento::Fiado) {
                            ui.radio_value(&mut r.forma, forma, forma.rotulo());
                        }
                    });
                });
                let mut feito = false;
                if acao == Acao::Salvar
                    && let (Some(valor), Some(data)) = (r.valor.ler_dinheiro(), r.data.ler(data::ler))
                {
                    let resultado = c.app.receber_fiado(&RecebimentoFiado {
                        id: NOVO,
                        venda_id: f.venda.id,
                        data,
                        valor,
                        forma_pagamento: r.forma,
                    });
                    feito = c.avisos.conferir(resultado).is_some();
                    if feito {
                        c.avisos.sucesso("Recebimento registrado.");
                    }
                }
                (acao == Acao::Fechar || feito, feito)
            }
        };
        if fechar {
            self.aberta = None;
        }
        mudou
    }
}

/// `Some` para cliente fiel; verdadeiro se está na hora de um brinde.
fn fidelidade(dados: &Dados, x: &Cliente) -> Option<bool> {
    let h = dados.historico.get(&x.id).copied().unwrap_or_default();
    dados.regra.fiel(x.fiel, &h).then(|| dados.regra.merece_brinde(x.fiel, &h))
}

fn mostrar_fidelidade(ui: &mut Ui, dados: &Dados, x: &Cliente, merece: bool, itens: &mut Vec<ItemPedido>) {
    let resumo = dados.regra.resumo(&dados.historico.get(&x.id).copied().unwrap_or_default());
    ui.horizontal(|ui| {
        lista::selo_fiel(ui, merece, &resumo);
        ui.strong(if merece { "Cliente fiel: hora do brinde!" } else { "Cliente fiel" });
    });
    ui.add(egui::Label::new(RichText::new(&resumo).weak()).wrap());
    if itens.iter().any(|i| i.brinde) {
        return;
    }
    let produtos: Vec<(Id, String)> = dados
        .cardapio
        .produtos
        .iter()
        .filter(|p| p.produto.ativo)
        .map(|p| (p.produto.id, p.produto.nome_completo()))
        .collect();
    let mut novo = None;
    let sugestao = match dados.regra.brinde.as_str() {
        "" => "Escolha o produto".to_owned(),
        brinde => format!("Sugestão: {brinde}"),
    };
    seletor(ui, "Dar um brinde neste pedido", "brinde", &mut novo, &produtos, &sugestao);
    itens.extend(novo.map(|id| ItemPedido { sabores: vec![id], unidades: 1, brinde: true }));
}

fn quantas(vendas: usize) -> String {
    if vendas == 1 { "1 venda".to_owned() } else { format!("{vendas} vendas") }
}

fn nome_do_cliente(dados: &Dados, id: Option<Id>) -> String {
    dados.clientes.iter().find(|x| Some(x.id) == id).map(|x| x.nome.clone()).unwrap_or_default()
}

fn tabela_de_vendas(
    ui: &mut Ui,
    vendas: &[Venda],
    cliente: impl Fn(Option<Id>) -> String,
    mut acoes: impl FnMut(&mut Ui, &Venda),
) {
    lista::tabela(
        ui,
        "vendas",
        &[
            ("Nº", Column::exact(45.0)),
            ("Data", Column::exact(95.0)),
            ("Itens", Column::remainder().at_least(150.0).clip(true)),
            ("Cliente", Column::initial(120.0).clip(true)),
            ("Canal", Column::exact(65.0)),
            ("Pagamento", Column::exact(85.0)),
            ("Total", Column::exact(100.0)),
            ("", Column::exact(130.0)),
        ],
        vendas.len(),
        "Nenhuma venda neste período.",
        |linha, i| {
            let v = &vendas[i];
            lista::texto(linha, v.id.to_string());
            lista::texto(linha, v.data_hora.format("%d/%m %H:%M").to_string());
            lista::texto(linha, v.itens_em_texto());
            lista::texto(linha, cliente(v.cliente_id));
            lista::texto(linha, v.canal.rotulo());
            lista::texto(linha, v.forma_pagamento.rotulo());
            linha.col(|ui| {
                if v.cancelada() {
                    lista::etiqueta(ui, "Cancelada", true);
                } else {
                    ui.label(v.total.to_string());
                }
            });
            linha.col(|ui| acoes(ui, v));
        },
    );
}

fn detalhes(ui: &mut Ui, v: &Venda, cliente: &str) {
    ui.label(format!(
        "{}  •  {}  •  {}",
        v.data_hora.format("%d/%m/%Y às %H:%M"),
        v.canal.rotulo(),
        v.forma_pagamento.rotulo()
    ));
    if !cliente.is_empty() {
        ui.label(format!("Cliente: {cliente}"));
    }
    if let StatusVenda::Cancelada { em, motivo } = &v.status {
        lista::etiqueta(ui, &format!("Cancelada em {}: {motivo}", em.format("%d/%m/%Y às %H:%M")), true);
    }
    ui.separator();
    let linha = |ui: &mut Ui, texto: &str, valor: String| {
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(valor);
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(egui::Label::new(texto).wrap());
                });
            });
        });
    };
    for i in &v.itens {
        let valor = i.preco_unitario.vezes(i.quantidade).unwrap_or_default();
        linha(ui, &format!("{}× {}", i.quantidade.escrever(1), i.descricao), valor.to_string());
    }
    if v.desconto > Dinheiro::ZERO {
        linha(ui, "Desconto", format!("- {}", v.desconto));
    }
    if v.taxa_entrega > Dinheiro::ZERO {
        linha(ui, "Taxa de entrega", v.taxa_entrega.to_string());
    }
    ui.separator();
    linha(ui, "Total", v.total.to_string());
}
