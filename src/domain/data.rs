use chrono::{Datelike, Days, NaiveDate, Weekday};

use super::despesa::Frequencia;
use crate::erro::ErroData;

/// Ano gravado quando só se sabe o dia e o mês; bissexto, para aceitar 29/02.
const ANO_DESCONHECIDO: i32 = 1904;

pub fn escrever(data: NaiveDate) -> String {
    data.format("%d/%m/%Y").to_string()
}

/// Lê "dd/mm/aaaa" ou "dd/mm/aa".
pub fn ler(texto: &str) -> Result<NaiveDate, ErroData> {
    let (dia, mes, ano) = separar(texto)?;
    let ano = ano.ok_or(ErroData::Invalida)?;
    NaiveDate::from_ymd_opt(ano, mes, dia).ok_or(ErroData::Inexistente)
}

/// Lê um aniversário, em que o ano é opcional.
pub fn ler_aniversario(texto: &str) -> Result<NaiveDate, ErroData> {
    let (dia, mes, ano) = separar(texto)?;
    NaiveDate::from_ymd_opt(ano.unwrap_or(ANO_DESCONHECIDO), mes, dia).ok_or(ErroData::Inexistente)
}

pub fn escrever_aniversario(data: NaiveDate) -> String {
    if data.year() == ANO_DESCONHECIDO { data.format("%d/%m").to_string() } else { escrever(data) }
}

fn separar(texto: &str) -> Result<(u32, u32, Option<i32>), ErroData> {
    let texto = texto.trim();
    if texto.is_empty() {
        return Err(ErroData::Vazia);
    }
    let partes: Vec<&str> = texto.split('/').collect();
    if partes.iter().any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit())) {
        return Err(ErroData::Invalida);
    }
    let numero = |p: &str| p.parse::<u32>().map_err(|_| ErroData::Invalida);
    let ano = match partes.get(2) {
        None => None,
        Some(a) if a.len() == 2 || a.len() == 4 => {
            let valor = a.parse::<i32>().map_err(|_| ErroData::Invalida)?;
            Some(if a.len() == 2 { 2000 + valor } else { valor })
        }
        Some(_) => return Err(ErroData::Invalida),
    };
    match partes.as_slice() {
        [dia, mes] | [dia, mes, _] => Ok((numero(dia)?, numero(mes)?, ano)),
        _ => Err(ErroData::Invalida),
    }
}

/// Acrescenta as barras enquanto o usuário digita só os números.
pub fn mascarar(texto: &str) -> String {
    let mut saida = String::new();
    let (mut barras, mut digitos) = (0, 0);
    for c in texto.chars() {
        let separa = c == '/' || digitos == 2;
        if barras < 2 && separa && digitos > 0 && (c == '/' || c.is_ascii_digit()) {
            saida.push('/');
            (barras, digitos) = (barras + 1, 0);
        }
        if c.is_ascii_digit() && digitos < 4 {
            saida.push(c);
            digitos += 1;
        }
    }
    saida
}

pub fn primeiro_dia_do_mes(data: NaiveDate) -> NaiveDate {
    data.with_day(1).unwrap_or(data)
}

pub fn ultimo_dia_do_mes(data: NaiveDate) -> NaiveDate {
    somar_meses(primeiro_dia_do_mes(data), 1, 1).pred_opt().unwrap_or(data)
}

/// Anda `meses` a partir do mês de `data`, caindo em `dia` ou no último dia do mês.
pub fn somar_meses(data: NaiveDate, meses: i32, dia: u32) -> NaiveDate {
    let indice = data.year() * 12 + data.month0() as i32 + meses;
    let (ano, mes) = (indice.div_euclid(12), indice.rem_euclid(12) as u32 + 1);
    (28..=dia.clamp(28, 31))
        .rev()
        .map(|limite| dia.min(limite))
        .find_map(|d| NaiveDate::from_ymd_opt(ano, mes, d))
        .unwrap_or(data)
}

pub fn proximo_vencimento(data: NaiveDate, frequencia: Frequencia, dia_mes: u32) -> NaiveDate {
    match frequencia {
        Frequencia::Semanal => data.checked_add_days(Days::new(7)).unwrap_or(data),
        Frequencia::Mensal => somar_meses(data, 1, dia_mes),
    }
}

const MESES: [&str; 12] = [
    "Janeiro",
    "Fevereiro",
    "Março",
    "Abril",
    "Maio",
    "Junho",
    "Julho",
    "Agosto",
    "Setembro",
    "Outubro",
    "Novembro",
    "Dezembro",
];

/// "Dezembro de 2026".
pub fn mes_por_extenso(data: NaiveDate) -> String {
    let nome = MESES.get(data.month0() as usize).copied().unwrap_or_default();
    format!("{nome} de {}", data.year())
}

/// "dez/26", para o eixo dos gráficos.
pub fn mes_abreviado(data: NaiveDate) -> String {
    let nome = MESES.get(data.month0() as usize).copied().unwrap_or_default().to_lowercase();
    format!("{}/{:02}", nome.chars().take(3).collect::<String>(), data.year() % 100)
}

pub fn nome_do_dia(dia: Weekday) -> &'static str {
    match dia {
        Weekday::Mon => "Segunda-feira",
        Weekday::Tue => "Terça-feira",
        Weekday::Wed => "Quarta-feira",
        Weekday::Thu => "Quinta-feira",
        Weekday::Fri => "Sexta-feira",
        Weekday::Sat => "Sábado",
        Weekday::Sun => "Domingo",
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn dia(texto: &str) -> NaiveDate {
        ler(texto).unwrap()
    }

    #[test]
    fn le_datas() {
        assert_eq!(ler("05/03/2026"), Ok(NaiveDate::from_ymd_opt(2026, 3, 5).unwrap()));
        assert_eq!(ler("5/3/26"), ler("05/03/2026"));
        assert_eq!(ler("31/02/2026"), Err(ErroData::Inexistente));
        for texto in ["05/03", "05-03-2026", "05/03/202", "/03/2026", "1/2/3/4", "abc"] {
            assert_eq!(ler(texto), Err(ErroData::Invalida), "{texto}");
        }
        assert_eq!(ler(" "), Err(ErroData::Vazia));
    }

    #[test]
    fn aniversario_aceita_ano_opcional() {
        assert_eq!(escrever_aniversario(ler_aniversario("29/02").unwrap()), "29/02");
        assert_eq!(escrever_aniversario(ler_aniversario("10/05/1990").unwrap()), "10/05/1990");
    }

    #[test]
    fn mascara_insere_barras() {
        for (digitado, esperado) in
            [("0", "0"), ("05", "05"), ("050", "05/0"), ("05032026", "05/03/2026"), ("5/3/2026", "5/3/2026")]
        {
            assert_eq!(mascarar(digitado), esperado);
        }
        assert_eq!(mascarar("05/03/20269"), "05/03/2026");
        assert_eq!(mascarar("5//3"), "5/3");
    }

    #[test]
    fn mensal_no_dia_31_volta_ao_31_depois_de_fevereiro() {
        let mut data = dia("31/12/2026");
        let mut vistos = Vec::new();
        for _ in 0..4 {
            data = proximo_vencimento(data, Frequencia::Mensal, 31);
            vistos.push(escrever(data));
        }
        assert_eq!(vistos, ["31/01/2027", "28/02/2027", "31/03/2027", "30/04/2027"]);
        assert_eq!(ultimo_dia_do_mes(dia("10/02/2028")), dia("29/02/2028"));
    }
}
