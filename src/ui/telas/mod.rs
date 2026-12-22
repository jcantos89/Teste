mod clientes;
mod configuracoes;
mod despesas;
mod estoque;
mod funcionarios;
mod insumos;
mod produtos;
mod vendas;

use eframe::egui::Ui;
use egui_phosphor::regular as icones;

use super::componentes::avisos::Avisos;
use super::componentes::cartao::cartao;
use crate::application::Aplicacao;
use crate::application::cadastros::{Cadastro, Exclusao};
use crate::domain::Id;
use crate::domain::configuracao::Tema;

/// O que toda tela pode usar.
pub struct Contexto<'a> {
    pub app: &'a mut Aplicacao,
    pub avisos: &'a mut Avisos,
    pub tema: &'a mut Tema,
}

macro_rules! secoes {
    ($($var:ident => $icone:path, $titulo:literal;)+) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Secao { $($var),+ }

        impl Secao {
            pub const TODAS: &'static [Self] = &[$(Self::$var),+];

            pub fn icone(self) -> &'static str {
                match self { $(Self::$var => $icone),+ }
            }

            pub fn titulo(self) -> &'static str {
                match self { $(Self::$var => $titulo),+ }
            }
        }
    };
}

secoes! {
    Dashboard => icones::CHART_BAR, "Dashboard";
    Vendas => icones::SHOPPING_CART, "Vendas";
    Produtos => icones::PIZZA, "Produtos";
    Insumos => icones::CARROT, "Insumos";
    Estoque => icones::PACKAGE, "Estoque";
    Clientes => icones::USERS, "Clientes";
    Funcionarios => icones::IDENTIFICATION_BADGE, "Funcionários";
    Despesas => icones::RECEIPT, "Despesas";
    Receitas => icones::COINS, "Receitas";
    Financas => icones::CHART_LINE_UP, "Finanças";
    Impostos => icones::BANK, "Impostos";
    Relatorios => icones::FILE_TEXT, "Relatórios";
    Configuracoes => icones::GEAR, "Configurações";
}

/// Estado de cada tela, preservado ao trocar de seção.
#[derive(Default)]
pub struct Telas {
    vendas: vendas::Tela,
    estoque: estoque::Tela,
    insumos: insumos::Tela,
    produtos: produtos::Tela,
    clientes: clientes::Tela,
    funcionarios: funcionarios::Tela,
    despesas: despesas::Tela,
}

impl Telas {
    pub fn recarregar(&mut self) {
        self.vendas.recarregar();
        self.estoque.recarregar();
        self.insumos.recarregar();
        self.produtos.recarregar();
        self.clientes.recarregar();
        self.funcionarios.recarregar();
        self.despesas.recarregar();
    }

    pub fn mostrar(&mut self, secao: Secao, ui: &mut Ui, c: &mut Contexto<'_>) {
        let etapa = match secao {
            Secao::Vendas => return self.vendas.mostrar(ui, c),
            Secao::Estoque => return self.estoque.mostrar(ui, c),
            Secao::Insumos => return self.insumos.mostrar(ui, c),
            Secao::Produtos => return self.produtos.mostrar(ui, c),
            Secao::Clientes => return self.clientes.mostrar(ui, c),
            Secao::Funcionarios => return self.funcionarios.mostrar(ui, c),
            Secao::Despesas => return self.despesas.mostrar(ui, c),
            Secao::Configuracoes => return configuracoes::mostrar(ui, c),
            Secao::Receitas | Secao::Financas | Secao::Impostos | Secao::Relatorios => 4,
            Secao::Dashboard => 5,
        };
        cartao(ui, "Em construção", |ui| {
            ui.label(format!("Esta tela será entregue na Etapa {etapa} do projeto."));
        });
    }
}

/// Exclui um cadastro e explica o que aconteceu.
fn excluir_cadastro(c: &mut Contexto<'_>, tipo: Cadastro, id: Id) {
    let resultado = c.app.excluir(tipo, id);
    match c.avisos.conferir(resultado) {
        Some(Exclusao::Excluido) => c.avisos.sucesso("Excluído."),
        Some(Exclusao::Desativado) => {
            c.avisos
                .sucesso("Tem histórico, por isso foi desativado. Marque \"Mostrar inativos\" para vê-lo.");
        }
        None => {}
    }
}
