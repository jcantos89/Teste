//! Nomes dos arquivos de backup e quais guardar.

use chrono::{NaiveDate, NaiveDateTime};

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
