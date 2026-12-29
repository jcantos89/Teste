//! Nomes dos arquivos de backup e quais guardar.

use chrono::{NaiveDate, NaiveDateTime};

use super::data;

/// Quantos backups automáticos guardar. Conta arquivos, e não dias corridos:
/// quem volta de férias ainda encontra os sete últimos.
pub const COPIAS_AUTOMATICAS: usize = 7;

const INICIO: &str = "pizzaria-automatico-";

pub fn nome_automatico(data: NaiveDate) -> String {
    format!("{INICIO}{data}.db")
}

pub fn nome_manual(quando: NaiveDateTime) -> String {
    format!("pizzaria-backup-{}.db", quando.format("%Y-%m-%d-%Hh%Mm%S"))
}

pub fn nome_antes_de_restaurar(quando: NaiveDateTime) -> String {
    format!("pizzaria-antes-de-restaurar-{}.db", quando.format("%Y-%m-%d-%Hh%Mm%S"))
}

/// Sugestão de nome para levar os dados a outro computador.
pub fn nome_exportacao(data: NaiveDate) -> String {
    format!("pizzaria-dados-{data}.db")
}

/// O que há em um banco, para o usuário comparar antes de trocar um pelo outro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResumoDosDados {
    pub estabelecimento: String,
    pub produtos: i64,
    pub clientes: i64,
    pub vendas: i64,
    pub ultima_venda: Option<NaiveDateTime>,
}

impl ResumoDosDados {
    /// "Pizzaria do Zé: 120 vendas (última em 28/12/2026 às 21:40), 142 produtos e 30 clientes."
    pub fn descricao(&self) -> String {
        let contar = |n: i64, um: &str, varios: &str| format!("{n} {}", if n == 1 { um } else { varios });
        let ultima = self
            .ultima_venda
            .map(|q| format!(" (última em {} às {})", data::escrever(q.date()), q.format("%H:%M")))
            .unwrap_or_default();
        format!(
            "{}: {}{ultima}, {} e {}.",
            self.estabelecimento,
            contar(self.vendas, "venda", "vendas"),
            contar(self.produtos, "produto", "produtos"),
            contar(self.clientes, "cliente", "clientes"),
        )
    }
}

/// Data de um backup automático. Qualquer outro nome devolve `None`, para que
/// a limpeza nunca alcance um arquivo que não foi criado por ela.
pub fn data_do_automatico(nome: &str) -> Option<NaiveDate> {
    let data = nome.strip_prefix(INICIO)?.strip_suffix(".db")?.parse().ok()?;
    (nome_automatico(data) == nome).then_some(data)
}

/// Backups automáticos que já podem ser apagados.
pub fn excedentes(mut datas: Vec<NaiveDate>) -> Vec<NaiveDate> {
    datas.sort_unstable_by(|a, b| b.cmp(a));
    datas.split_off(COPIAS_AUTOMATICAS.min(datas.len()))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn so_reconhece_os_proprios_arquivos() {
        let data: NaiveDate = "2026-12-22".parse().unwrap();
        assert_eq!(data_do_automatico(&nome_automatico(data)), Some(data));
        let agora = data.and_hms_opt(18, 5, 9).unwrap();
        assert_eq!(nome_manual(agora), "pizzaria-backup-2026-12-22-18h05m09.db");
        for outro in [
            "pizzaria.db",
            &nome_manual(agora),
            &nome_antes_de_restaurar(agora),
            &nome_exportacao(data),
            "pizzaria-automatico-2026-12-22 (cópia).db",
            "pizzaria-automatico-2026-2-3.db",
        ] {
            assert_eq!(data_do_automatico(outro), None, "{outro}");
        }
    }

    #[test]
    fn guarda_os_sete_mais_recentes() {
        let dia = |d| NaiveDate::from_ymd_opt(2026, 12, d).unwrap();
        assert_eq!(excedentes((1..=9).map(dia).collect()), [dia(2), dia(1)]);
        assert!(excedentes((1..=7).map(dia).collect()).is_empty());
    }
}
