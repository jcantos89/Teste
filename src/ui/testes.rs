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
