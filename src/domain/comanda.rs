//! Comanda da cozinha, no formato da bobina das impressoras térmicas de cupom.
//!
//! Todas as letras têm a mesma largura, então basta contar caracteres para saber o que cabe.

use chrono::NaiveDateTime;

use super::dinheiro::Dinheiro;
use super::venda::{Canal, FormaPagamento};

enum_codigo! {
    /// Largura da bobina.
    Papel {
        // A impressora não alcança as bordas; ver `largura_util`.
        Mm80 => "80", "80 mm";
        Mm58 => "58", "58 mm";
    }
}

impl Papel {
    /// Largura da bobina, em milímetros.
    pub fn largura(self) -> f32 {
        match self {
            Self::Mm80 => 80.0,
            Self::Mm58 => 58.0,
        }
    }

    /// Parte que as impressoras alcançam, em milímetros.
    pub fn largura_util(self) -> f32 {
        match self {
            Self::Mm80 => 72.0,
            Self::Mm58 => 48.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Letra {
    Normal,
    Media,
    Grande,
}

impl Letra {
    /// Quantos caracteres cabem em uma linha.
    pub fn colunas(self, papel: Papel) -> usize {
        match (papel, self) {
            (Papel::Mm80, Self::Normal) => 38,
            (Papel::Mm80, Self::Media) => 26,
            (Papel::Mm80, Self::Grande) => 17,
            (Papel::Mm58, Self::Normal) => 28,
            (Papel::Mm58, Self::Media) => 19,
            (Papel::Mm58, Self::Grande) => 13,
        }
    }
}

/// Uma linha pronta, que cabe no papel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Linha {
    pub texto: String,
    pub letra: Letra,
    pub negrito: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemComanda {
    pub quantidade: String,
    pub nome: String,
    /// Sabores da pizza ou produtos do combo, um por linha.
    pub detalhes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comanda {
    pub estabelecimento: String,
    pub numero: i64,
    pub quando: NaiveDateTime,
    pub canal: Canal,
    /// Vazio na venda sem cliente.
    pub cliente: String,
    pub telefone: String,
    pub endereco: String,
    pub bairro: String,
    pub itens: Vec<ItemComanda>,
    /// Soma das quantidades.
    pub unidades: String,
    pub total: Dinheiro,
    pub pagamento: FormaPagamento,
}

impl Comanda {
    /// Entrega sem endereço: o motoboy não saberia aonde ir.
    pub fn falta_endereco(&self) -> bool {
        self.canal == Canal::Delivery && self.endereco.is_empty() && self.bairro.is_empty()
    }

    pub fn linhas(&self, papel: Papel) -> Vec<Linha> {
        let mut f = Folha { papel, linhas: Vec::new() };
        f.centro(&self.estabelecimento, Letra::Normal);
        f.centro(&format!("PEDIDO {}", self.numero), Letra::Grande);
        f.centro(&self.canal.rotulo().to_uppercase(), Letra::Media);
        f.centro(&self.quando.format("%d/%m/%Y %H:%M").to_string(), Letra::Normal);
        if !self.cliente.is_empty() {
            f.risco();
            f.texto("Cliente", Letra::Normal, false);
            f.texto(&self.cliente, Letra::Media, true);
            f.texto(&self.telefone, Letra::Media, false);
        }
        f.risco();
        for (numero, item) in (1..).zip(&self.itens) {
            let inicio = format!("{numero}) ");
            let recuo = inicio.chars().count();
            f.recuado(&inicio, recuo, &format!("{}x {}", item.quantidade, item.nome), Letra::Media, true);
            for detalhe in &item.detalhes {
                f.recuado("   - ", 5, detalhe, Letra::Media, false);
            }
        }
        f.risco();
        f.texto(&format!("Total de itens: {}", self.unidades), Letra::Normal, true);
        f.texto(&format!("{} - {}", self.total, self.pagamento.rotulo()), Letra::Normal, true);
        if self.canal == Canal::Delivery {
            f.risco();
            f.texto("ENTREGAR EM", Letra::Normal, true);
            if self.falta_endereco() {
                f.texto("Endereço não informado", Letra::Grande, true);
            }
            f.texto(&self.endereco, Letra::Grande, true);
            f.texto(&self.bairro, Letra::Grande, true);
        }
        f.linhas
    }

    /// Pedido inventado, para experimentar a impressora.
    pub fn exemplo(estabelecimento: String, quando: NaiveDateTime) -> Self {
        let item = |quantidade: &str, nome: &str, detalhes: &[&str]| ItemComanda {
            quantidade: quantidade.to_owned(),
            nome: nome.to_owned(),
            detalhes: detalhes.iter().map(|&d| d.to_owned()).collect(),
        };
        Self {
            estabelecimento,
            numero: 0,
            quando,
            canal: Canal::Delivery,
            cliente: "Teste de impressão".to_owned(),
            telefone: "(11) 90000-0000".to_owned(),
            endereco: "Rua das Acácias, 123, apto 45".to_owned(),
            bairro: "Jardim São João".to_owned(),
            itens: vec![
                item("1", "Pizza meio a meio (Grande)", &["1/2 Calabresa", "1/2 Portuguesa"]),
                item("100", "Esfiha de carne", &[]),
            ],
            unidades: "101".to_owned(),
            total: Dinheiro::ZERO,
            pagamento: FormaPagamento::Dinheiro,
        }
    }
}

struct Folha {
    papel: Papel,
    linhas: Vec<Linha>,
}

impl Folha {
    fn risco(&mut self) {
        let texto = "-".repeat(Letra::Normal.colunas(self.papel));
        self.linhas.push(Linha { texto, letra: Letra::Normal, negrito: false });
    }

    fn centro(&mut self, texto: &str, letra: Letra) {
        let colunas = letra.colunas(self.papel);
        for parte in quebrar(texto, colunas) {
            let margem = (colunas - parte.chars().count()) / 2;
            let texto = format!("{}{parte}", " ".repeat(margem));
            self.linhas.push(Linha { texto, letra, negrito: true });
        }
    }

    fn texto(&mut self, texto: &str, letra: Letra, negrito: bool) {
        self.recuado("", 0, texto, letra, negrito);
    }

    /// A primeira linha começa com `inicio`; as outras, com `recuo` espaços.
    fn recuado(&mut self, inicio: &str, recuo: usize, texto: &str, letra: Letra, negrito: bool) {
        let partes = quebrar(texto, letra.colunas(self.papel) - recuo);
        for (i, parte) in partes.into_iter().enumerate() {
            let texto =
                if i == 0 { format!("{inicio}{parte}") } else { format!("{}{parte}", " ".repeat(recuo)) };
            self.linhas.push(Linha { texto, letra, negrito });
        }
    }
}

/// Quebra entre palavras; uma palavra maior que a linha é cortada. Texto vazio não gera linha.
fn quebrar(texto: &str, colunas: usize) -> Vec<String> {
    let mut linhas: Vec<String> = Vec::new();
    for palavra in texto.split_whitespace() {
        if let Some(linha) = linhas.last_mut()
            && linha.chars().count() + 1 + palavra.chars().count() <= colunas
        {
            linha.push(' ');
            linha.push_str(palavra);
            continue;
        }
        let letras: Vec<char> = palavra.chars().collect();
        linhas.extend(letras.chunks(colunas.max(1)).map(|parte| parte.iter().collect::<String>()));
    }
    linhas
}

#[cfg(test)]
mod testes {
    use super::*;

    fn exemplo() -> Comanda {
        let quando = "2026-12-29T20:15:00".parse().unwrap();
        Comanda::exemplo("Pizzaria do Zé".into(), quando)
    }

    fn textos(c: &Comanda, papel: Papel) -> Vec<String> {
        c.linhas(papel).into_iter().map(|l| l.texto).collect()
    }

    #[test]
    fn traz_o_pedido_e_o_endereco_grande() {
        let linhas = exemplo().linhas(Papel::Mm80);
        let textos: Vec<&str> = linhas.iter().map(|l| l.texto.as_str()).collect();
        for esperado in [
            "1) 1x Pizza meio a meio",
            "   (Grande)",
            "   - 1/2 Calabresa",
            "   - 1/2 Portuguesa",
            "2) 100x Esfiha de carne",
            "Total de itens: 101",
        ] {
            assert!(textos.contains(&esperado), "{esperado}: {textos:#?}");
        }
        let entrega = linhas.iter().position(|l| l.texto == "ENTREGAR EM").unwrap();
        assert!(linhas[entrega + 1..].iter().all(|l| l.letra == Letra::Grande && l.negrito));
        assert_eq!(textos[entrega + 1..].join(" "), "Rua das Acácias, 123, apto 45 Jardim São João");
    }

    #[test]
    fn nada_passa_da_largura_do_papel() {
        let mut c = exemplo();
        c.cliente = "Maximiliano".repeat(6);
        c.endereco = "Avenidaprofessorfranciscomorato".repeat(2);
        c.itens[0].detalhes.push("1/3 Frango com Catupiry e muçarela de búfala".into());
        for &papel in Papel::TODOS {
            for l in c.linhas(papel) {
                assert!(l.texto.chars().count() <= l.letra.colunas(papel), "{papel:?} {l:?}");
            }
        }
        assert!(textos(&c, Papel::Mm58).concat().contains("Maximilian"));
    }

    #[test]
    fn so_a_entrega_tem_endereco() {
        let mut c = exemplo();
        c.canal = Canal::Balcao;
        assert!(!c.falta_endereco() && !textos(&c, Papel::Mm80).concat().contains("Acácias"));
        c.canal = Canal::Delivery;
        (c.endereco, c.bairro) = (String::new(), String::new());
        assert!(c.falta_endereco() && textos(&c, Papel::Mm80).join(" ").contains("Endereço não informado"));
    }
}
