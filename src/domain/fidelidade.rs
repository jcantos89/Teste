//! Quem é cliente fiel e quando ele merece um brinde.

use super::data;
use super::venda::HistoricoCliente;

/// Ajustada pelo dono em Configurações.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegraFidelidade {
    /// Pedidos no período para virar fiel e, depois, para cada novo brinde.
    pub pedidos: u32,
    pub dias: u32,
    /// O que costuma ser dado, só como lembrete ("Uma esfiha").
    pub brinde: String,
}

impl Default for RegraFidelidade {
    fn default() -> Self {
        Self { pedidos: 5, dias: 90, brinde: "Uma esfiha".to_owned() }
    }
}

impl RegraFidelidade {
    /// `marcado` é a escolha do dono, que vale mesmo sem os pedidos.
    pub fn fiel(&self, marcado: bool, h: &HistoricoCliente) -> bool {
        marcado || h.recentes >= self.pedidos as usize
    }

    /// "7 pedidos nos últimos 90 dias. Último brinde em 10/12/2026."
    pub fn resumo(&self, h: &HistoricoCliente) -> String {
        let pedidos = if h.recentes == 1 { "1 pedido".to_owned() } else { format!("{} pedidos", h.recentes) };
        let brinde = match h.ultimo_brinde {
            Some(em) => format!("Último brinde em {}.", data::escrever(em.date())),
            None => "Ainda não ganhou brinde.".to_owned(),
        };
        format!("{pedidos} nos últimos {} dias. {brinde}", self.dias)
    }

    pub fn merece_brinde(&self, marcado: bool, h: &HistoricoCliente) -> bool {
        self.fiel(marcado, h) && (h.ultimo_brinde.is_none() || h.desde_o_brinde >= self.pedidos as usize)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn brinde_volta_a_ser_devido_depois_de_novos_pedidos() {
        let regra = RegraFidelidade::default();
        let mut h = HistoricoCliente { recentes: 4, ..HistoricoCliente::default() };
        assert!(!regra.fiel(false, &h) && regra.fiel(true, &h) && regra.merece_brinde(true, &h));
        h.recentes = 5;
        assert!(regra.fiel(false, &h) && regra.merece_brinde(false, &h));
        h.ultimo_brinde = Some(chrono::NaiveDateTime::default());
        h.desde_o_brinde = 4;
        assert!(regra.fiel(false, &h) && !regra.merece_brinde(false, &h));
        h.desde_o_brinde = 5;
        assert!(regra.merece_brinde(false, &h));
    }
}
