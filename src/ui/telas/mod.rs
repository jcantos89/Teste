mod clientes;
mod configuracoes;
mod dashboard;
mod despesas;
mod estoque;
mod financas;
mod formularios;
mod funcionarios;
mod impostos;
mod impressao;
mod insumos;
mod produtos;
mod receitas;
mod relatorios;
mod transferencia;
mod vendas;

pub use transferencia::Transferencia;

use eframe::egui::Ui;
use egui_phosphor::regular as icones;

use super::componentes::avisos::Avisos;
use crate::application::Aplicacao;
use crate::application::cadastros::{Cadastro, Exclusao};
use crate::domain::Id;
use crate::domain::configuracao::Tema;

/// O que toda tela pode usar.
pub struct Contexto<'a> {
    pub app: &'a mut Aplicacao,
    pub avisos: &'a mut Avisos,
    pub tema: &'a mut Tema,
    /// Nome mostrado no menu.
    pub nome_estabelecimento: &'a mut String,
    /// A tela liga isto depois de restaurar um backup.
    pub dados_trocados: bool,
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
    dashboard: dashboard::Tela,
    vendas: vendas::Tela,
    estoque: estoque::Tela,
    insumos: insumos::Tela,
    produtos: produtos::Tela,
    clientes: clientes::Tela,
    funcionarios: funcionarios::Tela,
    despesas: despesas::Tela,
    receitas: receitas::Tela,
    financas: financas::Tela,
    impostos: impostos::Tela,
    relatorios: relatorios::Tela,
    configuracoes: configuracoes::Tela,
}

impl Telas {
    #[cfg(test)]
    pub fn pedir_restauracao(&mut self, arquivo: std::path::PathBuf) {
        self.configuracoes.pedir_restauracao(arquivo);
    }

    pub fn recarregar(&mut self) {
        self.dashboard.recarregar();
        self.vendas.recarregar();
        self.estoque.recarregar();
        self.insumos.recarregar();
        self.produtos.recarregar();
        self.clientes.recarregar();
        self.funcionarios.recarregar();
        self.despesas.recarregar();
        self.receitas.recarregar();
        self.financas.recarregar();
        self.impostos.recarregar();
        self.configuracoes.recarregar();
    }

    pub fn mostrar(&mut self, secao: Secao, ui: &mut Ui, c: &mut Contexto<'_>) {
        match secao {
            Secao::Dashboard => self.dashboard.mostrar(ui, c),
            Secao::Vendas => self.vendas.mostrar(ui, c),
            Secao::Estoque => self.estoque.mostrar(ui, c),
            Secao::Insumos => self.insumos.mostrar(ui, c),
            Secao::Produtos => self.produtos.mostrar(ui, c),
            Secao::Clientes => self.clientes.mostrar(ui, c),
            Secao::Funcionarios => self.funcionarios.mostrar(ui, c),
            Secao::Despesas => self.despesas.mostrar(ui, c),
            Secao::Receitas => self.receitas.mostrar(ui, c),
            Secao::Financas => self.financas.mostrar(ui, c),
            Secao::Impostos => self.impostos.mostrar(ui, c),
            Secao::Relatorios => self.relatorios.mostrar(ui, c),
            Secao::Configuracoes => self.configuracoes.mostrar(ui, c),
        }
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

/// Nome do item, ou vazio se ele não existe.
fn nome_na_lista(itens: &[(Id, String)], id: Id) -> &str {
    itens.iter().find(|(x, _)| *x == id).map_or("", |(_, nome)| nome)
}
