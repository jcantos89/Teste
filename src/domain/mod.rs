//! Modelos e regras do negócio. Não conhece banco de dados nem interface.

/// Cria um enum gravado no banco por um código e mostrado por um rótulo.
macro_rules! enum_codigo {
    ($(#[$meta:meta])* $nome:ident { $($var:ident => $codigo:literal, $rotulo:literal;)+ }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $nome { $($var),+ }

        impl $nome {
            pub const TODOS: &'static [Self] = &[$(Self::$var),+];

            /// Valor gravado no banco.
            pub fn codigo(self) -> &'static str {
                match self { $(Self::$var => $codigo),+ }
            }

            /// Texto mostrado ao usuário.
            pub fn rotulo(self) -> &'static str {
                match self { $(Self::$var => $rotulo),+ }
            }
        }

        impl $crate::domain::EnumCodigo for $nome {
            fn de_codigo(codigo: &str) -> Option<Self> {
                Self::TODOS.iter().copied().find(|v| v.codigo() == codigo)
            }
        }
    };
}
pub(crate) use enum_codigo;

pub trait EnumCodigo: Sized {
    fn de_codigo(codigo: &str) -> Option<Self>;
}

/// Identificador de um registro no banco.
pub type Id = i64;

/// Id de um registro que ainda não foi salvo.
pub const NOVO: Id = 0;

pub mod analise;
pub mod backup;
pub mod cliente;
pub mod cnpj;
pub mod comanda;
pub mod configuracao;
pub mod data;
pub mod despesa;
pub mod dinheiro;
pub mod estoque;
pub mod fidelidade;
pub mod financeiro;
pub mod funcionario;
pub mod imposto;
pub mod insumo;
pub mod mei;
mod numero;
pub mod percentual;
pub mod precificacao;
pub mod produto;
pub mod quantidade;
pub mod receita;
pub mod texto;
pub mod venda;
