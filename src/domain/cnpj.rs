/// Mantém só letras e números, em maiúsculas.
fn limpar(texto: &str) -> String {
    texto.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_uppercase()).collect()
}

/// "12345678000195" vira "12.345.678/0001-95". Outros tamanhos voltam como vieram.
pub fn formatar(texto: &str) -> String {
    let c = limpar(texto);
    if c.len() != 14 {
        return texto.trim().to_owned();
    }
    format!("{}.{}.{}/{}-{}", &c[..2], &c[2..5], &c[5..8], &c[8..12], &c[12..])
}

/// Confere os dígitos verificadores. Aceita o formato com letras, emitido desde julho de 2026.
pub fn valido(texto: &str) -> bool {
    let c = limpar(texto);
    let bytes = c.as_bytes();
    if bytes.len() != 14
        || !bytes[12..].iter().all(u8::is_ascii_digit)
        || bytes.iter().all(|b| *b == bytes[0])
    {
        return false;
    }
    // Cada caractere vale seu código ASCII menos 48; os pesos vão de 2 a 9, da direita para a esquerda.
    let digito = |parte: &[u8]| {
        let soma: u32 =
            parte.iter().rev().zip((2..=9).cycle()).map(|(b, peso)| u32::from(b - b'0') * peso).sum();
        match soma % 11 {
            0 | 1 => 0,
            resto => 11 - resto,
        }
    };
    u32::from(bytes[12] - b'0') == digito(&bytes[..12]) && u32::from(bytes[13] - b'0') == digito(&bytes[..13])
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn confere_digitos_dos_dois_formatos() {
        assert!(valido("11.222.333/0001-81"));
        assert!(valido("12.abc.345/01de-35"));
        for errado in ["11.222.333/0001-82", "00000000000000", "123", "", "12ABC34501DEAB"] {
            assert!(!valido(errado), "{errado}");
        }
        assert_eq!(formatar("11222333000181"), "11.222.333/0001-81");
        assert_eq!(formatar(" 123 "), "123");
    }
}
