use std::fmt;

use super::dinheiro::Dinheiro;
use super::numero;
use crate::erro::ErroNumero;

enum_codigo! {
    /// Unidade em que o estoque é guardado.
    UnidadeBase {
        Grama => "g", "g";
        Mililitro => "mL", "mL";
        Unidade => "un", "un";
    }
}

enum_codigo! {
    /// Unidade que o usuário escolhe para comprar e ver o insumo.
    UnidadeExibicao {
        Quilo => "kg", "Quilo (kg)";
        Grama => "g", "Grama (g)";
        Litro => "L", "Litro (L)";
        Mililitro => "mL", "Mililitro (mL)";
        Unidade => "un", "Unidade (un)";
        Caixa => "cx", "Caixa (cx)";
    }
}

impl UnidadeExibicao {
    pub fn base(self) -> UnidadeBase {
        match self {
            Self::Quilo | Self::Grama => UnidadeBase::Grama,
            Self::Litro | Self::Mililitro => UnidadeBase::Mililitro,
            Self::Unidade | Self::Caixa => UnidadeBase::Unidade,
        }
    }

    /// Unidades base por unidade de exibição; `None` na caixa, que o usuário informa.
    pub fn fator_fixo(self) -> Option<i64> {
        match self {
            Self::Quilo | Self::Litro => Some(1000),
            Self::Grama | Self::Mililitro | Self::Unidade => Some(1),
            Self::Caixa => None,
        }
    }
}

/// Quantidade em milésimos da unidade base.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Quantidade(i64);

impl Quantidade {
    pub const ZERO: Self = Self(0);

    pub const fn de_milesimos(milesimos: i64) -> Self {
        Self(milesimos)
    }

    pub const fn milesimos(self) -> i64 {
        self.0
    }

    pub const fn unidades(quantidade: i64) -> Self {
        Self(quantidade.saturating_mul(1000))
    }

    pub const fn negada(self) -> Self {
        Self(self.0.saturating_neg())
    }

    /// Lê o que o usuário digitou na unidade de exibição ("1,5" kg → 1.500 g).
    pub fn ler(texto: &str, fator: i64) -> Result<Self, ErroNumero> {
        numero::ler(texto, 3)?.checked_mul(fator).map(Self).ok_or(ErroNumero::GrandeDemais)
    }

    /// Escreve na unidade de exibição, com até três casas ("1,5").
    pub fn escrever(self, fator: i64) -> String {
        match numero::multiplicar_dividir(self.0, 1, fator) {
            Some(valor) => numero::escrever_curto(valor, 3),
            None => "?".to_owned(),
        }
    }
}

/// Custo de uma unidade base, em milionésimos de real.
///
/// Centavos não bastam: 1 g de farinha a R$ 5,00/kg custa R$ 0,005.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CustoUnitario(i64);

/// Milésimos de unidade × milionésimos de real → centavos.
const ESCALA_CUSTO: i64 = 10_000_000;

impl CustoUnitario {
    pub const ZERO: Self = Self(0);

    pub const fn de_milionesimos(milionesimos: i64) -> Self {
        Self(milionesimos)
    }

    pub const fn milionesimos(self) -> i64 {
        self.0
    }

    /// Custo por unidade base de uma compra; `None` se a quantidade não for positiva.
    pub fn da_compra(total: Dinheiro, quantidade: Quantidade) -> Option<Self> {
        numero::multiplicar_dividir(total.centavos(), ESCALA_CUSTO, quantidade.milesimos()).map(Self)
    }

    /// Converte o preço da unidade de exibição (R$ por kg) para a unidade base.
    pub fn de_preco(preco: Dinheiro, fator: i64) -> Option<Self> {
        numero::multiplicar_dividir(preco.centavos(), 10_000, fator).map(Self)
    }

    /// Preço da unidade de exibição, arredondado para centavos.
    pub fn preco_por(self, fator: i64) -> Result<Dinheiro, ErroNumero> {
        self.total(Quantidade::de_milesimos(fator.saturating_mul(1000)))
    }

    /// Custo da quantidade informada, arredondado para centavos.
    pub fn total(self, quantidade: Quantidade) -> Result<Dinheiro, ErroNumero> {
        numero::multiplicar_dividir(self.0, quantidade.milesimos(), ESCALA_CUSTO)
            .map(Dinheiro::de_centavos)
            .ok_or(ErroNumero::GrandeDemais)
    }
}

impl fmt::Display for CustoUnitario {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "R$ {}", numero::escrever(self.0, 6))
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn converte_unidades() {
        let farinha = Quantidade::ler("1,5", 1000).unwrap();
        assert_eq!(farinha, Quantidade::de_milesimos(1_500_000));
        assert_eq!(farinha.escrever(1000), "1,5");
        assert_eq!(farinha.escrever(1), "1.500");
        // Caixa com 12: meia caixa são 6 unidades.
        assert_eq!(Quantidade::ler("0,5", 12).unwrap().escrever(1), "6");
    }

    #[test]
    fn custo_por_grama_nao_perde_precisao() {
        // 25 kg de farinha por R$ 112,50 = R$ 0,0045 por grama.
        let quantidade = Quantidade::ler("25", 1000).unwrap();
        let custo = CustoUnitario::da_compra(Dinheiro::de_centavos(11_250), quantidade).unwrap();
        assert_eq!(custo, CustoUnitario::de_milionesimos(4_500));
        assert_eq!(custo.total(quantidade), Ok(Dinheiro::de_centavos(11_250)));
        // 300 g custam R$ 1,35.
        assert_eq!(custo.total(Quantidade::ler("300", 1).unwrap()), Ok(Dinheiro::de_centavos(135)));
    }

    #[test]
    fn compra_sem_quantidade_nao_tem_custo() {
        assert_eq!(CustoUnitario::da_compra(Dinheiro::de_centavos(100), Quantidade::ZERO), None);
    }
}
