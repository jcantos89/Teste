//! Conversão entre os tipos do domínio e as colunas do SQLite.

use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSql, ToSqlOutput, ValueRef};

use crate::domain::EnumCodigo;
use crate::domain::despesa::Frequencia;
use crate::domain::dinheiro::Dinheiro;
use crate::domain::estoque::TipoMovimento;
use crate::domain::funcionario::Vinculo;
use crate::domain::imposto::{CodigoTributo, RegimeTributario};
use crate::domain::insumo::FormaPagamentoCompra;
use crate::domain::percentual::Percentual;
use crate::domain::produto::TipoProduto;
use crate::domain::quantidade::{CustoUnitario, Quantidade, UnidadeExibicao};
use crate::domain::venda::{Canal, FormaPagamento};

macro_rules! inteiros {
    ($($tipo:ty: $de:ident, $para:ident;)+) => {$(
        impl ToSql for $tipo {
            fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
                Ok(self.$para().into())
            }
        }
        impl FromSql for $tipo {
            fn column_result(valor: ValueRef<'_>) -> FromSqlResult<Self> {
                i64::column_result(valor).map(Self::$de)
            }
        }
    )+};
}

macro_rules! codigos {
    ($($tipo:ty),+ $(,)?) => {$(
        impl ToSql for $tipo {
            fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
                Ok(self.codigo().into())
            }
        }
        impl FromSql for $tipo {
            fn column_result(valor: ValueRef<'_>) -> FromSqlResult<Self> {
                Self::de_codigo(valor.as_str()?).ok_or(FromSqlError::InvalidType)
            }
        }
    )+};
}

inteiros! {
    Dinheiro: de_centavos, centavos;
    Percentual: de_centesimos, centesimos;
    Quantidade: de_milesimos, milesimos;
    CustoUnitario: de_milionesimos, milionesimos;
}

codigos!(
    Frequencia,
    TipoMovimento,
    Vinculo,
    FormaPagamentoCompra,
    TipoProduto,
    UnidadeExibicao,
    Canal,
    FormaPagamento,
    RegimeTributario,
    CodigoTributo
);
