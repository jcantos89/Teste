//! Windows: desenha pelo driver da impressora, que cuida dos acentos e do corte do papel.
#![allow(unsafe_code)] // A impressão do Windows só existe como API em C.

use std::ptr::{null, null_mut};

use windows_sys::Win32::Graphics::Gdi::{
    CreateDCW, CreateFontW, DEFAULT_CHARSET, DeleteDC, DeleteObject, ExtTextOutW, FF_MODERN, FIXED_PITCH,
    FW_BOLD, FW_NORMAL, GetDeviceCaps, HDC, HORZRES, LOGPIXELSX, LOGPIXELSY, SelectObject, VERTRES,
};
use windows_sys::Win32::Graphics::Printing::{
    EnumPrintersW, PRINTER_ENUM_CONNECTIONS, PRINTER_ENUM_LOCAL, PRINTER_INFO_4W,
};
use windows_sys::Win32::Storage::Xps::{AbortDoc, DOCINFOW, EndDoc, EndPage, StartDocW, StartPage};

use super::Trabalho;
use crate::domain::comanda::Linha;
use crate::erro::{ErroApp, Resultado, invalido};

/// UTF-16 terminado em zero, como o Windows espera.
fn largo(texto: &str) -> Vec<u16> {
    texto.encode_utf16().chain([0]).collect()
}

pub fn listar() -> Resultado<Vec<String>> {
    let quais = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;
    let (mut bytes, mut quantas) = (0, 0);
    // SAFETY: sem área de destino, só informa quantos bytes são necessários.
    unsafe { EnumPrintersW(quais, null(), 4, null_mut(), 0, &mut bytes, &mut quantas) };
    if bytes == 0 {
        return Ok(Vec::new());
    }
    // `u64` garante o alinhamento da estrutura.
    let mut area = vec![0u64; (bytes as usize).div_ceil(8)];
    // SAFETY: a área tem pelo menos `bytes` bytes.
    let deu_certo =
        unsafe { EnumPrintersW(quais, null(), 4, area.as_mut_ptr().cast(), bytes, &mut bytes, &mut quantas) };
    if deu_certo == 0 {
        return invalido("Não foi possível listar as impressoras do Windows.");
    }
    // SAFETY: a chamada preencheu `quantas` estruturas no início da área, alinhada e ainda viva;
    // cada nome é nulo ou um texto terminado em zero dentro dela.
    let nomes = unsafe {
        std::slice::from_raw_parts(area.as_ptr().cast::<PRINTER_INFO_4W>(), quantas as usize)
            .iter()
            .filter(|p| !p.pPrinterName.is_null())
            .map(|p| {
                let tamanho = (0..).take_while(|&i| *p.pPrinterName.add(i) != 0).count();
                String::from_utf16_lossy(std::slice::from_raw_parts(p.pPrinterName, tamanho))
            })
            .collect()
    };
    Ok(nomes)
}

pub fn imprimir(impressora: &str, trabalho: &Trabalho) -> Resultado<()> {
    desenhar(impressora, trabalho, None).ok_or_else(|| ErroApp::Impressao(impressora.to_owned()))
}

/// Ligação com a impressora. Se o documento não chegar ao fim, é descartado.
struct Documento {
    hdc: HDC,
    aberto: bool,
}

impl Drop for Documento {
    fn drop(&mut self) {
        // SAFETY: `hdc` veio de `CreateDCW` e só é apagado aqui.
        unsafe {
            if self.aberto {
                AbortDoc(self.hdc);
            }
            DeleteDC(self.hdc);
        }
    }
}

/// `None` se a impressora recusar alguma etapa. `arquivo` só serve ao teste.
fn desenhar(impressora: &str, trabalho: &Trabalho, arquivo: Option<&str>) -> Option<()> {
    let (nome, titulo) = (largo(impressora), largo(&trabalho.titulo));
    let arquivo = arquivo.map(largo);
    // SAFETY: `nome` termina em zero e vive até o fim da função.
    let hdc = unsafe { CreateDCW(null(), nome.as_ptr(), null(), null()) };
    if hdc.is_null() {
        return None;
    }
    let mut documento = Documento { hdc, aberto: false };
    // SAFETY: `hdc` é válido enquanto `documento` existir.
    let medida = |qual: u32| unsafe { GetDeviceCaps(hdc, qual as i32) };
    let (pontos_x, pontos_y) = (medida(LOGPIXELSX), medida(LOGPIXELSY));
    let altura_da_pagina = medida(VERTRES);
    let largura = medida(HORZRES).min((trabalho.papel.largura_util() * pontos_x as f32 / 25.4) as i32);
    if largura <= 0 || pontos_x <= 0 || pontos_y <= 0 {
        return None;
    }

    let dados = DOCINFOW {
        cbSize: size_of::<DOCINFOW>() as i32,
        lpszDocName: titulo.as_ptr(),
        lpszOutput: arquivo.as_ref().map_or(null(), |a| a.as_ptr()),
        ..DOCINFOW::default()
    };
    // SAFETY: os textos apontados por `dados` vivem até o fim da função.
    if unsafe { StartDocW(hdc, &dados) } <= 0 {
        return None;
    }
    documento.aberto = true;
    // SAFETY: há um documento aberto em `hdc`.
    if unsafe { StartPage(hdc) } <= 0 {
        return None;
    }
    let mut y = 0;
    for linha in &trabalho.linhas {
        let coluna = largura / linha.letra.colunas(trabalho.papel) as i32;
        // A letra da Consolas tem cerca de 1,8 vez a altura da largura.
        let altura = (coluna as f32 * 1.8 * pontos_y as f32 / pontos_x as f32) as i32;
        let avanco = altura * 6 / 5;
        if y + avanco > altura_da_pagina && y > 0 {
            // SAFETY: há uma página aberta, e a próxima só começa depois de ela terminar.
            if unsafe { EndPage(hdc) <= 0 || StartPage(hdc) <= 0 } {
                return None;
            }
            y = 0;
        }
        escrever(hdc, y, altura, coluna, linha)?;
        y += avanco;
    }
    // SAFETY: fecha a página e o documento abertos acima.
    if unsafe { EndPage(hdc) <= 0 || EndDoc(hdc) <= 0 } {
        return None;
    }
    documento.aberto = false;
    Some(())
}

fn escrever(hdc: HDC, y: i32, altura: i32, coluna: i32, linha: &Linha) -> Option<()> {
    let fonte = largo("Consolas");
    let texto: Vec<u16> = linha.texto.encode_utf16().collect();
    // Cada letra na sua coluna, qualquer que seja a fonte que o Windows escolher.
    let avancos = vec![coluna; texto.len()];
    let peso = if linha.negrito { FW_BOLD } else { FW_NORMAL };
    // SAFETY: `hdc` é válido, os vetores vivem até o fim da chamada e `avancos` tem um valor por
    // unidade de `texto`. A fonte sai do `hdc` antes de ser apagada.
    unsafe {
        let letra = CreateFontW(
            -altura,
            coluna,
            0,
            0,
            peso as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET.into(),
            0,
            0,
            0,
            (FIXED_PITCH | FF_MODERN).into(),
            fonte.as_ptr(),
        );
        if letra.is_null() {
            return None;
        }
        let anterior = SelectObject(hdc, letra);
        let escrito = ExtTextOutW(hdc, 0, y, 0, null(), texto.as_ptr(), texto.len() as u32, avancos.as_ptr());
        SelectObject(hdc, anterior);
        DeleteObject(letra);
        (escrito != 0).then_some(())
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::domain::comanda::{Comanda, Papel};

    const PDF: &str = "Microsoft Print to PDF";

    /// No GitHub há a impressora de PDF do Windows; no Wine, pode não haver nenhuma.
    #[test]
    fn imprime_pelo_driver_do_windows() {
        let impressoras = listar().unwrap();
        println!("Impressoras: {impressoras:?}");
        let quando = "2026-12-29T20:15:00".parse().unwrap();
        let linhas = Comanda::exemplo("Pizzaria do Zé".into(), quando).linhas(Papel::Mm80);
        let trabalho = Trabalho { titulo: "Teste".into(), linhas, papel: Papel::Mm80 };
        assert!(imprimir("Impressora que não existe", &trabalho).is_err());
        if !impressoras.iter().any(|i| i == PDF) {
            assert!(std::env::var_os("GITHUB_ACTIONS").is_none(), "falta a {PDF}: {impressoras:?}");
            return;
        }
        let pasta = tempfile::tempdir().unwrap();
        let arquivo = pasta.path().join("comanda.pdf");
        desenhar(PDF, &trabalho, arquivo.to_str()).unwrap();
        // O Windows termina o arquivo depois de aceitar o documento.
        let pronto = (0..100).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(200));
            std::fs::read(&arquivo).is_ok_and(|b| b.starts_with(b"%PDF") && b.len() > 2000)
        });
        assert!(pronto, "o PDF não foi criado");
    }
}
