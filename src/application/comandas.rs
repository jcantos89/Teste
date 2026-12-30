use std::thread::{self, JoinHandle};

use super::Aplicacao;
use super::vendas::Cardapio;
use crate::domain::comanda::{Comanda, ItemComanda, Papel};
use crate::domain::produto::{Componente, TipoProduto};
use crate::domain::quantidade::Quantidade;
use crate::domain::venda::{Canal, VendaItem};
use crate::domain::{EnumCodigo, Id};
use crate::erro::{ErroApp, Resultado, invalido};
use crate::infrastructure::impressora::{self, Impressoras, Trabalho};
use crate::infrastructure::repositorios::venda::Filtro;
use crate::infrastructure::repositorios::{configuracao, venda as repositorio};

pub(super) const AUTOMATICA: &str = "comanda_automatica";
pub(super) const IMPRESSORA: &str = "comanda_impressora";
pub(super) const PAPEL: &str = "comanda_papel";

/// Como a comanda da cozinha sai neste computador.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpcoesDeComanda {
    /// Imprimir sempre que uma venda é finalizada.
    pub automatica: bool,
    /// `None` até o usuário escolher.
    pub impressora: Option<String>,
    pub papel: Papel,
}

/// Impressões em andamento, fora da linha principal para a tela não travar.
pub(super) struct Fila {
    impressoras: Impressoras,
    enviando: Vec<JoinHandle<Resultado<()>>>,
}

impl Default for Fila {
    fn default() -> Self {
        Self { impressoras: impressora::DO_SISTEMA, enviando: Vec::new() }
    }
}

impl Aplicacao {
    pub fn opcoes_de_comanda(&self) -> Resultado<OpcoesDeComanda> {
        let ler = |chave| configuracao::ler(&self.conexao, chave);
        Ok(OpcoesDeComanda {
            automatica: ler(AUTOMATICA)?.as_deref() != Some("0"),
            impressora: ler(IMPRESSORA)?.filter(|i| !i.is_empty()),
            papel: ler(PAPEL)?.as_deref().and_then(Papel::de_codigo).unwrap_or(Papel::Mm80),
        })
    }

    pub fn salvar_opcoes_de_comanda(&mut self, opcoes: &OpcoesDeComanda) -> Resultado<()> {
        let tx = self.conexao.transaction()?;
        configuracao::gravar(&tx, AUTOMATICA, if opcoes.automatica { "1" } else { "0" })?;
        configuracao::gravar(&tx, IMPRESSORA, opcoes.impressora.as_deref().unwrap_or_default())?;
        configuracao::gravar(&tx, PAPEL, opcoes.papel.codigo())?;
        tx.commit()?;
        Ok(())
    }

    /// Impressoras instaladas neste computador.
    pub fn impressoras(&self) -> Resultado<Vec<String>> {
        (self.fila.impressoras.listar)()
    }

    pub fn comanda(&self, venda: Id) -> Resultado<Comanda> {
        let achada = repositorio::listar(&self.conexao, Filtro::Venda(venda))?.into_iter().next();
        let Some(v) = achada else { return invalido("Esta venda não existe mais.") };
        let cliente = match v.cliente_id {
            Some(id) => self.clientes()?.into_iter().find(|c| c.id == id),
            None => None,
        };
        let (nome, telefone, endereco, bairro) =
            cliente.map(|c| (c.nome, c.telefone, c.endereco, c.bairro)).unwrap_or_default();
        let cardapio = self.cardapio()?;
        Ok(Comanda {
            estabelecimento: self.nome_estabelecimento()?,
            numero: v.id,
            quando: v.data_hora,
            canal: v.canal,
            cliente: nome,
            telefone,
            // Fora da entrega, o endereço do cliente não vai para o papel.
            endereco: if v.canal == Canal::Delivery { endereco } else { String::new() },
            bairro: if v.canal == Canal::Delivery { bairro } else { String::new() },
            unidades: Quantidade::de_milesimos(v.itens.iter().map(|i| i.quantidade.milesimos()).sum())
                .escrever(1),
            itens: v.itens.iter().map(|i| detalhar(&cardapio, i)).collect(),
            total: v.total,
            pagamento: v.forma_pagamento,
        })
    }

    pub fn comanda_de_teste(&self) -> Resultado<Comanda> {
        Ok(Comanda::exemplo(self.nome_estabelecimento()?, self.agora()))
    }

    /// Envia para a impressora escolhida e volta logo; o resultado vem em [`Self::impressoes_terminadas`].
    pub fn imprimir(&mut self, comanda: &Comanda) -> Resultado<()> {
        let opcoes = self.opcoes_de_comanda()?;
        let Some(nome) = opcoes.impressora else { return invalido("Escolha a impressora da cozinha.") };
        let trabalho = Trabalho {
            titulo: format!("Pedido {}", comanda.numero),
            linhas: comanda.linhas(opcoes.papel),
            papel: opcoes.papel,
        };
        let imprimir = self.fila.impressoras.imprimir;
        self.fila.enviando.push(thread::spawn(move || imprimir(&nome, &trabalho)));
        Ok(())
    }

    pub fn imprimindo(&self) -> bool {
        !self.fila.enviando.is_empty()
    }

    /// Resultado das impressões que acabaram desde a última chamada.
    pub fn impressoes_terminadas(&mut self) -> Vec<Resultado<()>> {
        let prontas = self.fila.enviando.extract_if(.., |t| t.is_finished()).collect::<Vec<_>>();
        prontas.into_iter().map(esperar).collect()
    }

    /// Ao fechar: a comanda da última venda ainda pode estar a caminho da impressora.
    pub fn esperar_impressoes(&mut self) {
        for envio in self.fila.enviando.drain(..) {
            if let Err(erro) = esperar(envio) {
                eprintln!("{erro}");
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn trocar_impressoras(&mut self, impressoras: Impressoras) {
        self.fila.impressoras = impressoras;
    }
}

fn esperar(envio: JoinHandle<Resultado<()>>) -> Resultado<()> {
    envio.join().unwrap_or_else(|_| Err(ErroApp::Impressao("impressora da cozinha".to_owned())))
}

fn detalhar(cardapio: &Cardapio, item: &VendaItem) -> ItemComanda {
    let quantidade = item.quantidade.escrever(1);
    let como_vendido =
        |detalhes| ItemComanda { quantidade: quantidade.clone(), nome: item.descricao.clone(), detalhes };
    let nome_do = |id| cardapio.produto(id).map(|p| p.produto.nome.clone());
    if !item.sabores.is_empty() {
        let partes = item.sabores.len();
        let sabores: Option<Vec<_>> =
            item.sabores.iter().map(|s| Some(format!("1/{partes} {}", nome_do(s.produto_id)?))).collect();
        // "Meio a meio (Grande): A / B" vira título e uma linha por sabor.
        let titulo = item.descricao.split(": ").next().unwrap_or_default();
        return match sabores {
            Some(detalhes) => ItemComanda {
                nome: format!("Pizza {}", titulo.replacen("Meio", "meio", 1)),
                quantidade,
                detalhes,
            },
            None => como_vendido(Vec::new()),
        };
    }
    let Some(produto) = cardapio.produto(item.produto_id).map(|p| &p.produto) else {
        return como_vendido(Vec::new());
    };
    let pizza =
        cardapio.categorias.iter().any(|c| c.id == produto.categoria_id && c.tipo == TipoProduto::Pizza);
    if pizza {
        let tamanho = match produto.tamanho.as_str() {
            "" => String::new(),
            t => format!(" ({t})"),
        };
        let brinde = if item.brinde { " (brinde)" } else { "" };
        let nome = format!("Pizza inteira{tamanho}{brinde}");
        return ItemComanda { quantidade, nome, detalhes: vec![produto.nome.clone()] };
    }
    // Combo: a cozinha precisa saber o que vai dentro, já multiplicado pela quantidade.
    let dentro = produto
        .ficha
        .iter()
        .filter_map(|f| {
            let Componente::Produto(id) = f.componente else { return None };
            let total = f.quantidade.milesimos() * item.quantidade.milesimos() / 1000;
            let nome = cardapio.produto(id)?.produto.nome_completo();
            Some(format!("{}x {nome}", Quantidade::de_milesimos(total).escrever(1)))
        })
        .collect();
    como_vendido(dentro)
}
