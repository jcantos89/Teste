//! Operam a interface como um usuário: clicam, digitam e conferem o que foi salvo.

use eframe::egui::accesskit::Role;
use eframe::egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use tempfile::TempDir;

use super::app::App;
use crate::application::Aplicacao;
use crate::config::Pastas;
use crate::domain::dinheiro::Dinheiro;
use crate::domain::quantidade::Quantidade;

struct Janela {
    tela: Harness<'static, Option<App>>,
    _pasta: TempDir,
}

impl Janela {
    fn abrir() -> Self {
        let pasta = tempfile::tempdir().unwrap();
        let mut aplicacao = Some(Aplicacao::iniciar(&Pastas::em(pasta.path())).unwrap());
        let tela = Harness::builder().with_size([1180.0, 760.0]).build_ui_state(
            move |ui, estado: &mut Option<App>| {
                if let Some(aplicacao) = aplicacao.take() {
                    *estado = Some(App::novo(ui.ctx(), aplicacao).unwrap());
                }
                estado.as_mut().unwrap().desenhar(ui);
            },
            None,
        );
        Self { tela, _pasta: pasta }
    }

    fn app(&self) -> &Aplicacao {
        &self.tela.state().as_ref().unwrap().aplicacao
    }

    /// Clica no último elemento clicável cujo texto contém `texto` (o da janela aberta).
    #[track_caller]
    fn clicar(&mut self, texto: &str) {
        let papeis = [Role::Button, Role::CheckBox, Role::RadioButton, Role::ComboBox];
        let nos: Vec<_> = self
            .tela
            .root()
            .query_all_by(|n| papeis.contains(&n.role()) && n.label().is_some_and(|l| l.contains(texto)))
            .collect();
        nos.last().unwrap_or_else(|| panic!("nada clicável com \"{texto}\"")).click();
        drop(nos);
        self.tela.run();
    }

    #[track_caller]
    fn digitar(&mut self, rotulo: &str, texto: &str) {
        let campo = self.tela.root().get_by(|n| {
            matches!(n.role(), Role::TextInput | Role::MultilineTextInput)
                && n.label().is_some_and(|l| l.starts_with(rotulo))
        });
        campo.scroll_to_me();
        self.tela.run();
        let campo = self.tela.root().get_by(|n| {
            matches!(n.role(), Role::TextInput | Role::MultilineTextInput)
                && n.label().is_some_and(|l| l.starts_with(rotulo))
        });
        campo.click();
        self.tela.run();
        self.tela.key_press_modifiers(Modifiers::COMMAND, Key::A);
        self.tela.run();
        // Um caractere por vez, como no teclado, para exercitar as máscaras.
        for c in texto.chars() {
            self.tela.event(eframe::egui::Event::Text(c.to_string()));
            self.tela.run();
        }
    }

    #[track_caller]
    fn escolher(&mut self, rotulo: &str, opcao: &str) {
        self.clicar(rotulo);
        self.clicar(opcao);
    }

    fn mostra(&self, texto: &str) -> bool {
        self.tela.query_all_by_label_contains(texto).next().is_some()
    }

    fn atalho(&mut self, tecla: Key) {
        self.tela.key_press_modifiers(Modifiers::COMMAND, tecla);
        self.tela.run();
    }

    fn criar_insumo(&mut self, nome: &str, custo: &str, estoque: &str) {
        self.clicar("Insumos");
        self.clicar("Novo insumo");
        self.digitar("Nome", nome);
        self.digitar("Custo por kg", custo);
        self.digitar("Estoque de hoje", estoque);
        self.clicar("Salvar");
    }
}

fn reais(centavos: i64) -> Dinheiro {
    Dinheiro::de_centavos(centavos)
}

#[test]
fn todas_as_telas_abrem() {
    let mut j = Janela::abrir();
    for secao in super::telas::Secao::TODAS {
        j.clicar(secao.titulo());
    }
    assert!(!j.mostra("Não foi possível"));
}

#[test]
fn cliente_valida_e_salva() {
    let mut j = Janela::abrir();
    j.clicar("Clientes");
    j.atalho(Key::N);
    j.atalho(Key::S);
    assert!(j.mostra("Preencha este campo."));
    j.digitar("Nome", "João");
    j.digitar("Telefone", "11987654321");
    j.digitar("Aniversário", "31021990");
    j.clicar("VIP");
    j.atalho(Key::S);
    assert!(j.mostra("Esta data não existe"));
    j.digitar("Aniversário", "10051990");
    j.atalho(Key::S);

    let clientes = j.app().clientes().unwrap();
    assert_eq!(clientes[0].nome, "João");
    assert_eq!(clientes[0].telefone, "(11) 98765-4321");
    assert_eq!(clientes[0].aniversario.unwrap().to_string(), "1990-05-10");
    assert_eq!(clientes[0].tags[0].nome, "VIP");
    assert!(j.mostra("Cliente salvo.") && j.mostra("(11) 98765-4321"));

    j.clicar("Excluir");
    j.clicar("Voltar");
    assert_eq!(j.app().clientes().unwrap().len(), 1);
    j.clicar("Excluir");
    j.clicar("Excluir");
    assert!(j.app().clientes().unwrap().is_empty());
}

#[test]
fn esc_fecha_o_formulario_sem_salvar() {
    let mut j = Janela::abrir();
    j.clicar("Clientes");
    j.atalho(Key::N);
    j.digitar("Nome", "Ana");
    j.tela.key_press(Key::Escape);
    j.tela.run();
    j.tela.key_press(Key::Escape);
    j.tela.run();
    assert!(!j.mostra("Novo cliente\n") && !j.mostra("Observações"));
    assert!(j.app().clientes().unwrap().is_empty());
}

#[test]
fn insumo_compra_e_produto() {
    let mut j = Janela::abrir();
    j.criar_insumo("Muçarela", "40", "10");
    let insumo = j.app().insumos().unwrap().remove(0);
    assert_eq!(insumo.estoque_atual, Quantidade::de_milesimos(10_000_000));

    j.clicar("Produtos");
    j.clicar("Novo produto");
    j.digitar("Nome", "Pizza de muçarela");
    j.escolher("Item", "Muçarela");
    j.digitar("Quantidade (g)", "500");
    assert!(j.mostra("Preço sugerido: R$ 50,00"));
    j.clicar("Salvar");
    assert_eq!(j.app().produtos().unwrap()[0].produto.preco_venda, reais(5000));

    j.clicar("Insumos");
    j.clicar("Registrar compra deste insumo");
    j.digitar("Quantidade (kg)", "10");
    j.digitar("Valor total", "600");
    // O botão de confirmar tem o mesmo texto do botão da tela e fica por último.
    j.atalho(Key::S);
    assert_eq!(j.app().compras().unwrap()[0].total, reais(60_000));

    j.clicar("Produtos");
    j.clicar("Revisar");
    j.clicar("Usar preço sugerido");
    let produto = j.app().produtos().unwrap().remove(0);
    assert_eq!((produto.produto.preco_venda, produto.revisar_preco), (reais(6250), false));
}

#[test]
fn editar_insumo_sem_mexer_no_custo_nao_perde_precisao() {
    let mut j = Janela::abrir();
    j.criar_insumo("Farinha", "4,50", "0");
    j.clicar("Registrar compra deste insumo");
    j.digitar("Quantidade (kg)", "3");
    j.digitar("Valor total", "10");
    j.atalho(Key::S);
    let antes = j.app().insumos().unwrap()[0].custo_medio;
    j.clicar("Editar");
    j.digitar("Avisar com menos", "2");
    j.clicar("Salvar");
    let depois = j.app().insumos().unwrap().remove(0);
    assert_eq!(depois.custo_medio, antes);
    assert!(depois.estoque_minimo > Quantidade::ZERO);
}

#[test]
fn despesa_recorrente_e_pagamento() {
    let mut j = Janela::abrir();
    j.clicar("Despesas");
    j.clicar("Nova despesa");
    j.digitar("Descrição", "Aluguel da loja");
    j.digitar("Valor", "2500");
    j.clicar("Já foi paga");
    j.clicar("Mensal");
    j.clicar("Salvar");
    let hoje = j.app().hoje();
    let despesas = j.app().despesas_do_mes(hoje).unwrap();
    assert_eq!((despesas.len(), despesas[0].valor, despesas[0].pago_em), (1, reais(250_000), None));
    j.clicar("Pagar hoje");
    assert_eq!(j.app().despesas_do_mes(hoje).unwrap()[0].pago_em, Some(hoje));
    j.clicar("Recorrentes");
    j.clicar("Pausar");
    assert!(!j.app().despesas_recorrentes().unwrap()[0].ativo);
}

#[test]
fn categoria_criada_no_formulario_ja_fica_escolhida() {
    let mut j = Janela::abrir();
    j.clicar("Despesas");
    j.clicar("Nova despesa");
    j.digitar("Descrição", "Honorários");
    j.digitar("Valor", "300");
    j.clicar("Criar outra categoria");
    j.digitar("Nova: categoria", "Contador");
    j.clicar("Criar");
    j.clicar("Salvar");
    let despesa = j.app().despesas_do_mes(j.app().hoje()).unwrap().remove(0);
    let categorias = j.app().itens_da_lista(crate::application::cadastros::Lista::CategoriaDespesa).unwrap();
    assert!(categorias.contains(&(despesa.categoria_id, "Contador".to_owned())));
}

#[test]
fn funcionario_e_pagamento_com_encargos() {
    let mut j = Janela::abrir();
    j.clicar("Funcionários");
    j.clicar("Novo funcionário");
    j.digitar("Nome", "Beto");
    j.digitar("Salário", "2000");
    j.clicar("Salvar");
    j.clicar("Pagar");
    j.clicar("Registrar pagamento");
    let id = j.app().funcionarios().unwrap()[0].id;
    let pagamento = j.app().pagamentos(id).unwrap().remove(0);
    assert_eq!((pagamento.valor, pagamento.fgts), (reais(200_000), reais(16_000)));
    j.clicar("Histórico de pagamentos");
    assert!(j.mostra("R$ 2.160,00"));
}

/// Cria pela interface duas pizzas grandes de R$ 50 e R$ 60 que levam 500 g de muçarela.
fn com_pizzas() -> Janela {
    let mut j = Janela::abrir();
    j.criar_insumo("Muçarela", "40", "10");
    j.clicar("Produtos");
    for (nome, preco) in [("Marguerita", "50"), ("Portuguesa", "60")] {
        j.clicar("Novo produto");
        j.digitar("Nome", nome);
        j.digitar("Tamanho", "Grande");
        j.escolher("Item", "Muçarela");
        j.digitar("Quantidade (g)", "500");
        j.clicar("Definir outro");
        j.digitar("Seu preço", preco);
        j.clicar("Salvar");
    }
    j.clicar("Vendas");
    j
}

#[test]
fn venda_meio_a_meio_e_cancelamento() {
    let mut j = com_pizzas();
    j.clicar("Marguerita (Grande)");
    j.clicar("Dividir com outro sabor");
    j.tela.get_by_role_and_label(Role::Button, "Portuguesa").click();
    j.tela.run();
    j.clicar("Aumentar");
    j.clicar("Delivery");
    j.digitar("Taxa de entrega", "8");
    // O pedido continua aqui depois de visitar outra tela.
    j.clicar("Clientes");
    j.clicar("Vendas");
    assert!(j.mostra("R$ 128,00"));
    j.atalho(Key::S);
    let hoje = j.app().hoje();
    let venda = j.app().vendas(hoje, hoje).unwrap().remove(0);
    assert_eq!((venda.total, venda.itens[0].sabores.len()), (reais(12_800), 2));
    let estoque = |j: &Janela| j.app().insumos().unwrap()[0].estoque_atual.milesimos();
    assert_eq!(estoque(&j), 9_000_000);

    j.clicar("Vendas realizadas");
    j.clicar("Ver detalhes");
    assert!(j.mostra("Taxa de entrega"));
    j.clicar("Fechar");
    j.clicar("Cancelar venda");
    j.atalho(Key::S);
    assert!(j.mostra("Preencha este campo."));
    j.digitar("Motivo", "Desistiu");
    j.atalho(Key::S);
    assert!(j.app().vendas(hoje, hoje).unwrap()[0].cancelada());
    assert_eq!(estoque(&j), 10_000_000);
}

#[test]
fn fiado_exige_cliente_e_e_recebido() {
    let mut j = com_pizzas();
    j.clicar("Portuguesa (Grande)");
    j.clicar("Fiado");
    j.atalho(Key::S);
    assert!(j.mostra("escolha o cliente"));
    j.clicar("Cadastrar cliente");
    j.digitar("Nome", "Ana");
    j.atalho(Key::S);
    j.atalho(Key::S);
    let aberto = j.app().fiados_em_aberto().unwrap().remove(0);
    assert_eq!(aberto.saldo(), reais(6000));

    j.tela.get_by_role_and_label(Role::Button, "Vendas realizadas").focus();
    let aba =
        j.tela.root().query_all_by(|n| n.role() == Role::Button && n.label().as_deref() == Some("Fiado"));
    aba.last().unwrap().click();
    j.tela.run();
    j.clicar("Receber");
    j.digitar("Valor recebido", "25");
    j.clicar("Registrar");
    assert_eq!(j.app().fiados_em_aberto().unwrap()[0].saldo(), reais(3500));

    j.clicar("Clientes");
    j.clicar("Histórico de pedidos");
    assert!(j.mostra("Ticket médio: R$ 60,00"));
}

#[test]
fn contagem_de_estoque_aparece_no_extrato() {
    let mut j = Janela::abrir();
    j.criar_insumo("Muçarela", "40", "10");
    j.clicar("Estoque");
    j.clicar("Contar");
    j.digitar("Quanto há de fato", "9,5");
    j.clicar("Salvar");
    assert_eq!(j.app().insumos().unwrap()[0].estoque_atual.milesimos(), 9_500_000);
    j.clicar("Ver entradas e saídas");
    assert!(j.mostra("-0,5 kg") && j.mostra("Contagem de estoque"));
}

#[test]
fn receita_manual_aparece_nas_financas() {
    let mut j = Janela::abrir();
    j.clicar("Receitas");
    j.atalho(Key::N);
    j.digitar("Descrição", "Festa da escola");
    j.digitar("Valor", "1500");
    j.atalho(Key::S);
    assert!(j.mostra("Festa da escola") && j.mostra("R$ 1.500,00"));
    j.clicar("Finanças");
    assert!(j.mostra("Eventos") && j.mostra("100,00%"));
    for aba in ["Dia a dia", "Mês a mês", "Mês anterior"] {
        j.clicar(aba);
    }
    assert!(!j.mostra("Não foi possível"));
}

#[test]
fn aliquota_do_simples_e_simulador() {
    let mut j = Janela::abrir();
    j.clicar("Impostos");
    j.clicar("Alíquotas");
    j.clicar("Simples Nacional");
    j.clicar("Editar");
    j.digitar("Faturamento dos últimos 12 meses", "300000");
    j.clicar("Usar 5,32%");
    j.clicar("Confirmei com meu contador");
    j.clicar("Salvar");
    let das = j.app().tributos().unwrap().remove(0);
    assert_eq!((das.aliquota.unwrap().centesimos(), das.confirmado), (532, true));
    j.clicar("Simulador");
    j.digitar("Valor do imposto", "532");
    assert!(j.mostra("R$ 10.000,00"));
    assert!(j.mostra("Registre vendas"));

    j.clicar("Alíquotas");
    j.clicar("Lucro Presumido");
    j.clicar("Estimativa do mês");
    assert!(j.mostra("O total está incompleto"));
}

#[test]
fn nome_do_estabelecimento_muda_no_menu() {
    let mut j = Janela::abrir();
    j.clicar("Configurações");
    j.digitar("Nome do estabelecimento", "Forno da Vila");
    j.digitar("CNPJ", "11222333000182");
    j.clicar("Salvar dados");
    assert!(j.mostra("CNPJ não é válido"));
    j.digitar("CNPJ", "11222333000181");
    j.clicar("Salvar dados");
    assert!(j.mostra("Forno da Vila"));
    assert_eq!(j.app().cnpj().unwrap(), "11.222.333/0001-81");
}

#[test]
fn clientes_por_ordem_de_gasto() {
    let mut j = Janela::abrir();
    j.clicar("Clientes");
    j.escolher("Ordenar por", "Maior ticket médio");
    assert!(!j.mostra("Não foi possível"));
}

#[test]
fn dashboard_guia_quem_comeca_e_mostra_as_vendas() {
    let mut j = Janela::abrir();
    assert!(j.mostra("Comece por aqui"));
    j = com_pizzas();
    j.clicar("Portuguesa (Grande)");
    j.atalho(Key::S);
    j.clicar("Dashboard");
    assert!(!j.mostra("Comece por aqui"));
    assert!(j.mostra("Já recebido: R$ 60,00") && j.mostra("O mais vendido do mês é Portuguesa (Grande)."));
    for periodo in ["60 dias", "90 dias"] {
        j.clicar(periodo);
    }
    assert!(j.mostra("Pizzas") && j.mostra("100,00%"));
    assert!(!j.mostra("Não foi possível"));
}

#[test]
fn restaurar_backup_troca_os_dados_e_esvazia_o_pedido() {
    let mut j = com_pizzas();
    let pasta = tempfile::tempdir().unwrap();
    let arquivo = j.app().fazer_backup(pasta.path()).unwrap();
    j.clicar("Configurações");
    assert!(j.mostra("Último backup automático"));
    j.digitar("Nome do estabelecimento", "Outro nome");
    j.clicar("Salvar dados");
    j.clicar("Vendas");
    j.clicar("Portuguesa (Grande)");
    j.clicar("Configurações");

    let abrir = |j: &mut Janela| {
        j.tela.state_mut().as_mut().unwrap().telas.pedir_restauracao(arquivo.clone());
        j.tela.run();
    };
    abrir(&mut j);
    j.clicar("Voltar");
    assert_eq!(j.app().nome_estabelecimento().unwrap(), "Outro nome");
    abrir(&mut j);
    j.clicar("Restaurar");
    assert!(j.mostra("Backup restaurado.") && j.mostra("Minha Pizzaria"));
    j.clicar("Vendas");
    j.atalho(Key::S);
    assert!(j.app().vendas(j.app().hoje(), j.app().hoje()).unwrap().is_empty());
    assert!(j.mostra("Adicione pelo menos um produto."));
}

#[test]
fn percentual_de_imposto_digitado_vale_no_calculo() {
    let mut j = com_pizzas();
    j.clicar("Portuguesa (Grande)"); // R$ 60,00
    j.atalho(Key::S);
    j.clicar("Impostos");
    j.clicar("Alíquotas");
    j.digitar("Percentual sobre o faturamento", "abc");
    j.clicar("Salvar percentual");
    assert!(j.mostra("Digite um número válido"));
    j.digitar("Percentual sobre o faturamento", "7,5");
    assert!(j.mostra("R$ 75,00 de imposto"));
    j.clicar("Salvar percentual");
    let hoje = j.app().hoje();
    assert_eq!(j.app().impostos_do_mes(hoje).unwrap().total, reais(450));
    j.clicar("Estimativa do mês");
    assert!(j.mostra("7,50%") && j.mostra("R$ 4,50") && !j.mostra("não confirmadas"));
    j.clicar("Alíquotas");
    j.digitar("Percentual sobre o faturamento", "10");
    j.clicar("Mudar só a partir deste mês");
    j.clicar("Salvar percentual");
    assert_eq!(j.app().tributos().unwrap().len(), 2);
    assert_eq!(j.app().impostos_do_mes(hoje).unwrap().total, reais(600));
}
