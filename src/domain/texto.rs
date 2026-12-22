/// Minúsculas e sem acentos, para que "acucar" encontre "Açúcar".
pub fn normalizar(texto: &str) -> String {
    texto
        .trim()
        .chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            outro => outro,
        })
        .collect()
}

pub fn so_digitos(texto: &str) -> String {
    texto.chars().filter(char::is_ascii_digit).collect()
}

/// Verdadeiro se o nome contém a busca ou o telefone contém os dígitos dela.
pub fn combina(busca: &str, nome: &str, telefone: &str) -> bool {
    let procurado = normalizar(busca);
    if procurado.is_empty() || normalizar(nome).contains(&procurado) {
        return true;
    }
    let digitos = so_digitos(busca);
    let parece_telefone = !busca.chars().any(char::is_alphabetic);
    parece_telefone && !digitos.is_empty() && so_digitos(telefone).contains(&digitos)
}

/// Junta partes não vazias com ", ".
pub fn juntar<'a>(partes: impl IntoIterator<Item = &'a str>) -> String {
    partes.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(", ")
}

/// "11987654321" → "(11) 98765-4321". Outros tamanhos ficam como digitados.
pub fn formatar_telefone(texto: &str) -> String {
    let d = so_digitos(texto);
    match d.len() {
        11 => format!("({}) {}-{}", &d[..2], &d[2..7], &d[7..]),
        10 => format!("({}) {}-{}", &d[..2], &d[2..6], &d[6..]),
        9 => format!("{}-{}", &d[..5], &d[5..]),
        8 => format!("{}-{}", &d[..4], &d[4..]),
        _ => texto.trim().to_owned(),
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn busca_ignora_acentos_e_formato_do_telefone() {
        assert!(combina("joao", "João da Silva", ""));
        assert!(combina("98765-43", "Ana", "(11) 98765-4321"));
        assert!(combina("", "Ana", ""));
        assert!(!combina("bia", "Ana", "(11) 98765-4321"));
        // Os dígitos de "rua 9" não devem virar busca por telefone.
        assert!(!combina("rua 9", "Ana", "(11) 98765-4321"));
        assert!(!combina("--", "Ana", "(11) 98765-4321"));
    }

    #[test]
    fn formata_telefones() {
        assert_eq!(formatar_telefone("11987654321"), "(11) 98765-4321");
        assert_eq!(formatar_telefone("11 3456 7890"), "(11) 3456-7890");
        assert_eq!(formatar_telefone(" ramal 12 "), "ramal 12");
    }
}
