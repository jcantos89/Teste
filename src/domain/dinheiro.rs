use std::fmt;
use std::iter::Sum;
use std::ops::{Add, Neg, Sub};
use std::str::FromStr;

use super::numero;
use super::quantidade::Quantidade;
use crate::erro::ErroNumero;

/// Valor em reais, guardado em centavos.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Dinheiro(i64);

impl Dinheiro {
    pub const ZERO: Self = Self(0);

    pub const fn de_centavos(centavos: i64) -> Self {
        Self(centavos)
    }

    pub const fn centavos(self) -> i64 {
        self.0
    }

    /// Preço unitário vezes a quantidade vendida.
    pub fn vezes(self, quantidade: Quantidade) -> Result<Self, ErroNumero> {
        numero::multiplicar_dividir(self.0, quantidade.milesimos(), 1000)
            .map(Self)
            .ok_or(ErroNumero::GrandeDemais)
    }

    /// Média por item; zero quando não há itens.
    pub fn dividido_por(self, itens: usize) -> Self {
        let itens = i64::try_from(itens).unwrap_or(i64::MAX);
        numero::multiplicar_dividir(self.0, 1, itens).map_or(Self::ZERO, Self)
    }
}

// Saturar é preferível a derrubar o programa; o limite passa de 92 quatrilhões de reais.
impl Add for Dinheiro {
    type Output = Self;
    fn add(self, outro: Self) -> Self {
        Self(self.0.saturating_add(outro.0))
    }
}

impl Sub for Dinheiro {
    type Output = Self;
    fn sub(self, outro: Self) -> Self {
        Self(self.0.saturating_sub(outro.0))
    }
}

impl Neg for Dinheiro {
    type Output = Self;
    fn neg(self) -> Self {
        Self(self.0.saturating_neg())
    }
}

impl Sum for Dinheiro {
    fn sum<I: Iterator<Item = Self>>(itens: I) -> Self {
        itens.fold(Self::ZERO, Add::add)
    }
}

impl std::ops::AddAssign for Dinheiro {
    fn add_assign(&mut self, outro: Self) {
        *self = *self + outro;
    }
}

impl fmt::Display for Dinheiro {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let texto = numero::escrever(self.0, 2);
        match texto.strip_prefix('-') {
            Some(positivo) => write!(f, "-R$ {positivo}"),
            None => write!(f, "R$ {texto}"),
        }
    }
}

impl FromStr for Dinheiro {
    type Err = ErroNumero;
    fn from_str(texto: &str) -> Result<Self, Self::Err> {
        let sem_simbolo = texto.replacen("R$", "", 1);
        numero::ler(&sem_simbolo, 2).map(Self)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn formata_e_le_de_volta() {
        for (centavos, texto) in [(0, "R$ 0,00"), (123_456, "R$ 1.234,56"), (-990, "-R$ 9,90")] {
            let valor = Dinheiro::de_centavos(centavos);
            assert_eq!(valor.to_string(), texto);
            assert_eq!(texto.parse(), Ok(valor));
        }
    }

    #[test]
    fn soma_sem_erro_de_centavos() {
        let total: Dinheiro = (0..1000).map(|_| Dinheiro::de_centavos(10)).sum();
        assert_eq!(total, Dinheiro::de_centavos(10_000));
    }
}
