//! Relatório simples em PDF: títulos e linhas com o valor alinhado à direita. E a comanda da cozinha.
//! Usa as fontes que todo leitor de PDF já tem, sem embutir fontes.

use std::path::Path;

use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref, Str};

use crate::domain::comanda::{Linha, Papel};
use crate::erro::{ErroApp, Resultado};

pub enum Bloco {
    Titulo(String),
    Secao(String),
    Linha(String, String),
    Total(String, String),
    Nota(String),
}

const LARGURA: f32 = 595.0;
const ALTURA: f32 = 842.0;
const MARGEM: f32 = 56.0;
const NORMAL: Name<'static> = Name(b"F1");
const NEGRITO: Name<'static> = Name(b"F2");

pub fn gravar(caminho: &Path, blocos: &[Bloco]) -> Resultado<()> {
    std::fs::write(caminho, montar(blocos))
        .map_err(|source| ErroApp::Arquivo { caminho: caminho.to_owned(), source })
}

fn montar(blocos: &[Bloco]) -> Vec<u8> {
    let mut paginas = vec![Content::new()];
    let mut y = ALTURA - MARGEM;
    for bloco in blocos {
        // Uma seção não fica sozinha no fim da página.
        let espaco = if matches!(bloco, Bloco::Secao(_)) { 70.0 } else { 18.0 };
        if y - espaco < MARGEM {
            paginas.push(Content::new());
            y = ALTURA - MARGEM;
        }
        let Some(pagina) = paginas.last_mut() else { break };
        match bloco {
            Bloco::Titulo(texto) => {
                y -= 20.0;
                escrever(pagina, NEGRITO, 18.0, MARGEM, y, texto);
                y -= 6.0;
            }
            Bloco::Secao(texto) => {
                y -= 30.0;
                escrever(pagina, NEGRITO, 12.0, MARGEM, y, texto);
                y -= 5.0;
                pagina.set_line_width(0.5).move_to(MARGEM, y).line_to(LARGURA - MARGEM, y).stroke();
            }
            Bloco::Linha(rotulo, valor) => {
                y -= 16.0;
                linha(pagina, NORMAL, y, rotulo, valor);
            }
            Bloco::Total(rotulo, valor) => {
                y -= 18.0;
                linha(pagina, NEGRITO, y, rotulo, valor);
            }
            Bloco::Nota(texto) => {
                for parte in quebrar(texto, 100) {
                    y -= 13.0;
                    escrever(pagina, NORMAL, 9.0, MARGEM, y, &parte);
                }
            }
        }
    }
    arquivo(paginas, (LARGURA, ALTURA), ["Helvetica", "Helvetica-Bold"])
}

/// Comanda em uma página da largura do papel. Devolve também a altura dela, em milímetros.
pub fn comanda(linhas: &[Linha], papel: Papel) -> (Vec<u8>, u32) {
    const PONTOS_POR_MM: f32 = 72.0 / 25.4;
    // Na Courier, cada letra ocupa 0,6 do tamanho.
    const LARGURA_DA_LETRA: f32 = 0.6;
    let util = papel.largura_util() * PONTOS_POR_MM;
    let largura = papel.largura() * PONTOS_POR_MM;
    let margem = (largura - util) / 2.0;
    let tamanho = |l: &Linha| util / l.letra.colunas(papel) as f32 / LARGURA_DA_LETRA;
    let soma: f32 = linhas.iter().map(|l| tamanho(l) * 1.2).sum();
    let altura_mm = ((soma + 2.0 * margem) / PONTOS_POR_MM).ceil();
    let altura = altura_mm * PONTOS_POR_MM;
    let mut pagina = Content::new();
    let mut y = altura - margem;
    for linha in linhas {
        y -= tamanho(linha) * 1.2;
        // O traço fino da Courier comum quase some no papel térmico.
        escrever(&mut pagina, NEGRITO, tamanho(linha), margem, y, &linha.texto);
    }
    (arquivo(vec![pagina], (largura, altura), ["Courier", "Courier-Bold"]), altura_mm as u32)
}

fn arquivo(paginas: Vec<Content>, (largura, altura): (f32, f32), fontes: [&str; 2]) -> Vec<u8> {
    let (catalogo, arvore, normal, negrito) = (Ref::new(1), Ref::new(2), Ref::new(3), Ref::new(4));
    let ids: Vec<(Ref, Ref)> =
        (5..).step_by(2).take(paginas.len()).map(|n| (Ref::new(n), Ref::new(n + 1))).collect();
    let mut pdf = Pdf::new();
    pdf.catalog(catalogo).pages(arvore);
    pdf.pages(arvore).kids(ids.iter().map(|(p, _)| *p)).count(ids.len().try_into().unwrap_or(i32::MAX));
    for (id, nome) in [normal, negrito].into_iter().zip(fontes) {
        pdf.type1_font(id).base_font(Name(nome.as_bytes())).encoding_predefined(Name(b"WinAnsiEncoding"));
    }
    for ((id, conteudo_id), conteudo) in ids.into_iter().zip(paginas) {
        let mut pagina = pdf.page(id);
        pagina.media_box(Rect::new(0.0, 0.0, largura, altura)).parent(arvore).contents(conteudo_id);
        pagina.resources().fonts().pair(NORMAL, normal).pair(NEGRITO, negrito);
        pagina.finish();
        pdf.stream(conteudo_id, &conteudo.finish());
    }
    pdf.finish()
}

fn linha(pagina: &mut Content, fonte: Name<'_>, y: f32, rotulo: &str, valor: &str) {
    const TAMANHO: f32 = 10.5;
    let curto: String = if rotulo.chars().count() > 70 {
        rotulo.chars().take(67).chain("...".chars()).collect()
    } else {
        rotulo.to_owned()
    };
    escrever(pagina, fonte, TAMANHO, MARGEM, y, &curto);
    escrever(pagina, fonte, TAMANHO, LARGURA - MARGEM - largura(valor) * TAMANHO, y, valor);
}

fn escrever(pagina: &mut Content, fonte: Name<'_>, tamanho: f32, x: f32, y: f32, texto: &str) {
    pagina.begin_text().set_font(fonte, tamanho).next_line(x, y).show(Str(&codificar(texto))).end_text();
}

/// A fonte padrão só tem os caracteres ocidentais; emojis viram "?".
fn codificar(texto: &str) -> Vec<u8> {
    texto
        .chars()
        .map(|c| match c {
            '•' => 0x95,
            '–' => 0x96,
            '—' => 0x97,
            '\u{20}'..='\u{7e}' | '\u{a0}'..='\u{ff}' => c as u8,
            _ => b'?',
        })
        .collect()
}

/// Largura de um valor numérico em Helvetica, para tamanho 1. Os algarismos têm a mesma no negrito.
fn largura(texto: &str) -> f32 {
    texto
        .chars()
        .map(|c| match c {
            ',' | '.' | ' ' => 0.278,
            '-' => 0.333,
            'R' => 0.722,
            '%' => 0.889,
            _ => 0.556,
        })
        .sum()
}

fn quebrar(texto: &str, limite: usize) -> Vec<String> {
    let mut linhas = vec![String::new()];
    for palavra in texto.split_whitespace() {
        match linhas.last_mut() {
            Some(l) if l.is_empty() => l.push_str(palavra),
            Some(l) if l.chars().count() + palavra.chars().count() < limite => {
                l.push(' ');
                l.push_str(palavra);
            }
            _ => linhas.push(palavra.to_owned()),
        }
    }
    linhas
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn cria_quantas_paginas_precisar() {
        let mut blocos = vec![Bloco::Titulo("Relatório de março 🍕".into())];
        blocos.extend((0..120).map(|i| Bloco::Linha(format!("Item {i}"), "R$ 1.234,50".into())));
        let pdf = montar(&blocos);
        assert!(pdf.starts_with(b"%PDF-"));
        let texto = String::from_utf8_lossy(&pdf);
        assert_eq!(texto.matches("/Type /Page\n").count(), 3);
        assert_eq!(codificar("ação 🍕"), b"a\xe7\xe3o ?");
    }
}
