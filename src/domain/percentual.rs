use std::fmt;
use std::str::FromStr;

use super::dinheiro::Dinheiro;
use super::numero;
use crate::erro::ErroNumero;

/// Percentual em centésimos de % (18,50% = 1850).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Percentual(i64);

impl Percentual {
    pub const ZERO: Self = Self(0);
    pub const CEM: Self = Self(10_000);

    pub const fn de_centesimos(centesimos: i64) -> Self {
        Self(centesimos)
    }

    pub const fn centesimos(self) -> i64 {
        self.0
    }

    pub const fn absoluto(self) -> Self {
        Self(self.0.saturating_abs())
    }

    /// Quanto `parte` representa de `total`; `None` se o total não for positivo.
    pub fn razao(parte: Dinheiro, total: Dinheiro) -> Option<Self> {
        numero::multiplicar_dividir(parte.centavos(), 10_000, total.centavos()).map(Self)
    }

    /// Parte de `valor` correspondente a este percentual.
    pub fn aplicar(self, valor: Dinheiro) -> Result<Dinheiro, ErroNumero> {
        numero::multiplicar_dividir(valor.centavos(), self.0, 10_000)
            .map(Dinheiro::de_centavos)
            .ok_or(ErroNumero::GrandeDemais)
    }
}

impl fmt::Display for Percentual {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}%", numero::escrever(self.0, 2))
    }
}

impl FromStr for Percentual {
    type Err = ErroNumero;
    fn from_str(texto: &str) -> Result<Self, Self::Err> {
        let texto = texto.trim();
        numero::ler(texto.strip_suffix('%').unwrap_or(texto), 2).map(Self)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn aplica_sobre_valor() {
        let base = Dinheiro::de_centavos(10_001);
        assert_eq!(Percentual::de_centesimos(1850).aplicar(base), Ok(Dinheiro::de_centavos(1850)));
        assert_eq!(Percentual::CEM.aplicar(base), Ok(base));
    }

    #[test]
    fn formata_e_le() {
        assert_eq!("18,5%".parse(), Ok(Percentual::de_centesimos(1850)));
        assert_eq!(Percentual::de_centesimos(1850).to_string(), "18,50%");
    }
}
