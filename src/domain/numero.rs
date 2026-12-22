//! Leitura e escrita de números no formato brasileiro, sem ponto flutuante.

use crate::erro::ErroNumero;

/// Lê "1.234,56" como inteiro com `casas` decimais (casas = 2 → 123456).
///
/// Sem vírgula, um único ponto que não separa exatamente três dígitos é aceito
/// como decimal ("12.50"), pois é o que o teclado numérico costuma produzir.
pub(super) fn ler(texto: &str, casas: usize) -> Result<i64, ErroNumero> {
    let limpo: String = texto.chars().filter(|c| !c.is_whitespace()).collect();
    if limpo.is_empty() {
        return Err(ErroNumero::Vazio);
    }
    let (negativo, corpo) = match limpo.strip_prefix('-') {
        Some(resto) => (true, resto),
        None => (false, limpo.as_str()),
    };

    let (inteira, decimal) = if let Some((i, d)) = corpo.split_once(',') {
        (sem_milhar(i)?, d.to_owned())
    } else if let Some((i, d)) = corpo.split_once('.').filter(|(_, d)| d.len() != 3 && !d.contains('.')) {
        (i.to_owned(), d.to_owned())
    } else {
        (sem_milhar(corpo)?, String::new())
    };

    let so_digitos = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if (inteira.is_empty() && decimal.is_empty()) || !so_digitos(&inteira) || !so_digitos(&decimal) {
        return Err(ErroNumero::Invalido);
    }
    if decimal.len() > casas {
        return Err(ErroNumero::CasasDemais(casas));
    }

    let valor: i64 = format!("{inteira}{decimal:0<casas$}").parse().map_err(|_| ErroNumero::GrandeDemais)?;
    Ok(if negativo { -valor } else { valor })
}

/// Remove os pontos de milhar, exigindo que estejam no lugar certo.
fn sem_milhar(texto: &str) -> Result<String, ErroNumero> {
    let mut grupos = texto.split('.');
    let primeiro = grupos.next().unwrap_or_default();
    let mut saida = primeiro.to_owned();
    for grupo in grupos {
        if grupo.len() != 3 || primeiro.is_empty() || primeiro.len() > 3 {
            return Err(ErroNumero::Invalido);
        }
        saida.push_str(grupo);
    }
    Ok(saida)
}

/// Escreve um inteiro com `casas` decimais como "1.234,56".
pub(super) fn escrever(valor: i64, casas: u32) -> String {
    let escala = 10_u64.pow(casas);
    let absoluto = valor.unsigned_abs();
    let inteira = (absoluto / escala).to_string();

    let mut saida = String::new();
    if valor < 0 {
        saida.push('-');
    }
    for (i, digito) in inteira.chars().enumerate() {
        if i > 0 && (inteira.len() - i).is_multiple_of(3) {
            saida.push('.');
        }
        saida.push(digito);
    }
    if casas > 0 {
        saida.push_str(&format!(",{:0largura$}", absoluto % escala, largura = casas as usize));
    }
    saida
}

/// Como [`escrever`], sem os zeros à direita ("1,500" vira "1,5").
pub(super) fn escrever_curto(valor: i64, casas: u32) -> String {
    let texto = escrever(valor, casas);
    if casas == 0 {
        return texto;
    }
    texto.trim_end_matches('0').trim_end_matches(',').to_owned()
}

/// `a * b / divisor`, arredondando o meio para longe de zero.
/// Retorna `None` se o resultado não couber ou o divisor não for positivo.
pub(super) fn multiplicar_dividir(a: i64, b: i64, divisor: i64) -> Option<i64> {
    if divisor <= 0 {
        return None;
    }
    let produto = i128::from(a) * i128::from(b);
    let divisor = i128::from(divisor);
    let metade = divisor / 2;
    let ajustado = if produto >= 0 { produto + metade } else { produto - metade };
    i64::try_from(ajustado / divisor).ok()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn le_formatos_comuns() {
        for (texto, esperado) in [
            ("12,50", 1250),
            ("12.50", 1250),
            ("12.5", 1250),
            ("1.234", 123_400),
            ("1.234,5", 123_450),
            ("1.234.567,89", 123_456_789),
            ("1234,56", 123_456),
            (" 7 ", 700),
            (",5", 50),
            ("-3,10", -310),
        ] {
            assert_eq!(ler(texto, 2), Ok(esperado), "texto: {texto}");
        }
    }

    #[test]
    fn recusa_textos_invalidos() {
        for texto in ["abc", "1,2,3", "1.23,4", ",", "-", "1234.567,00", "12a", "--1", "1.2.3", "٣"] {
            assert_eq!(ler(texto, 2), Err(ErroNumero::Invalido), "texto: {texto}");
        }
        assert_eq!(ler("  ", 2), Err(ErroNumero::Vazio));
        assert_eq!(ler("1,234", 2), Err(ErroNumero::CasasDemais(2)));
        assert_eq!(ler("99999999999999999999", 2), Err(ErroNumero::GrandeDemais));
    }

    #[test]
    fn escreve_com_milhar() {
        assert_eq!(escrever(0, 2), "0,00");
        assert_eq!(escrever(-5, 2), "-0,05");
        assert_eq!(escrever(123_456_789, 2), "1.234.567,89");
        assert_eq!(escrever_curto(1500, 3), "1,5");
        assert_eq!(escrever_curto(100_000, 3), "100");
    }

    #[test]
    fn arredonda_meio_para_longe_de_zero() {
        assert_eq!(multiplicar_dividir(5, 1, 10), Some(1));
        assert_eq!(multiplicar_dividir(-5, 1, 10), Some(-1));
        assert_eq!(multiplicar_dividir(4, 1, 10), Some(0));
        assert_eq!(multiplicar_dividir(1, 1, 0), None);
        assert_eq!(multiplicar_dividir(i64::MAX, 2, 1), None);
    }
}
