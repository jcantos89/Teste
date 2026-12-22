mod configuracoes;

use eframe::egui::Ui;
use egui_phosphor::regular as icones;

use super::app::App;
use super::componentes::cartao::cartao;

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

pub fn mostrar(secao: Secao, app: &mut App, ui: &mut Ui) {
    let etapa = match secao {
        Secao::Configuracoes => return configuracoes::mostrar(app, ui),
        Secao::Insumos | Secao::Produtos | Secao::Clientes | Secao::Funcionarios | Secao::Despesas => 2,
        Secao::Vendas | Secao::Estoque => 3,
        Secao::Receitas | Secao::Financas | Secao::Impostos | Secao::Relatorios => 4,
        Secao::Dashboard => 5,
    };
    cartao(ui, "Em construção", |ui| {
        ui.label(format!("Esta tela será entregue na Etapa {etapa} do projeto."));
    });
}
