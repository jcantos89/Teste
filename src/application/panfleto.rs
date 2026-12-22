//! Cardápio dos panfletos da loja: produtos e ingredientes, sem preço, estoque nem quantidades.

use std::collections::HashMap;

use super::Aplicacao;
use super::cadastros::Lista;
use crate::domain::dinheiro::Dinheiro;
use crate::domain::insumo::Insumo;
use crate::domain::percentual::Percentual;
use crate::domain::produto::{CategoriaProduto, Componente, FichaItem, Produto, TipoProduto};
use crate::domain::quantidade::{CustoUnitario, Quantidade, UnidadeExibicao};
use crate::domain::texto::normalizar;
use crate::domain::{Id, NOVO};
use crate::erro::{Resultado, invalido};

/// O que foi acrescentado ao banco.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CardapioCarregado {
    pub produtos: usize,
    pub insumos: usize,
}

type Itens = &'static [(&'static str, &'static [&'static str])];

struct Grupo {
    categoria: &'static str,
    tipo: TipoProduto,
    alcoolica: bool,
    /// Nome do produto e o que vai nele.
    itens: Itens,
}

const fn grupo(categoria: &'static str, tipo: TipoProduto, itens: Itens) -> Grupo {
    Grupo { categoria, tipo, alcoolica: false, itens }
}

/// Categoria, unidade e nomes. As bebidas são insumos delas mesmas.
const INGREDIENTES: &[(&str, UnidadeExibicao, &[&str])] = &[
    ("Queijo", UnidadeExibicao::Quilo, &["Muçarela", "Catupiry", "Cheddar", "Parmesão"]),
    (
        "Recheio",
        UnidadeExibicao::Quilo,
        &[
            "Alho",
            "Alho frito",
            "Atum",
            "Bacon",
            "Batata palha",
            "Brócolis",
            "Calabresa",
            "Carne",
            "Carne seca",
            "Cebola",
            "Ervilha",
            "Escarola",
            "Frango desfiado",
            "Manjericão",
            "Milho",
            "Orégano",
            "Palmito",
            "Pimenta",
            "Presunto",
            "Salada",
            "Tomate",
        ],
    ),
    ("Recheio", UnidadeExibicao::Unidade, &["Ovo"]),
    ("Recheio doce", UnidadeExibicao::Unidade, &["KitKat"]),
    (
        "Recheio doce",
        UnidadeExibicao::Quilo,
        &[
            "Açúcar caramelizado",
            "Açúcar de confeiteiro",
            "Banana",
            "Brigadeiro de chocolate",
            "Canela",
            "Chocolate ao leite",
            "Chocolate branco",
            "Chocolate forneável",
            "Coco ralado",
            "Confetti",
            "Doce de leite",
            "Goiabada",
            "Granulado",
            "Leite Moça",
            "Morango",
        ],
    ),
];

const GRUPOS: &[Grupo] = &[
    grupo(
        "Pizzas tradicionais",
        TipoProduto::Pizza,
        &[
            ("Bauru", &["Presunto", "Muçarela", "Tomate"]),
            ("Dois Queijos", &["Muçarela", "Catupiry"]),
            ("Marguerita", &["Muçarela", "Tomate", "Manjericão"]),
            ("Milho", &["Muçarela", "Milho"]),
            ("Muçarela", &["Muçarela", "Tomate"]),
            ("Toscana", &["Calabresa", "Muçarela"]),
            ("Toscana 2", &["Calabresa", "Muçarela", "Cebola"]),
        ],
    ),
    grupo(
        "Pizzas tradicionais 2",
        TipoProduto::Pizza,
        &[
            ("Muçarela com Bacon", &["Muçarela", "Bacon"]),
            ("Brócolis", &["Muçarela", "Brócolis"]),
            ("Calabresa com Catupiry", &["Calabresa", "Catupiry"]),
            ("Catupiry com Milho", &["Catupiry", "Milho"]),
            ("Escarola", &["Escarola", "Muçarela"]),
            ("Frango com Catupiry", &["Frango desfiado", "Catupiry"]),
            ("Frango com Cheddar", &["Frango desfiado", "Cheddar"]),
            ("Napolitana", &["Muçarela", "Tomate", "Parmesão"]),
            ("Portuguesa", &["Presunto", "Cebola", "Ovo", "Ervilha", "Milho", "Muçarela"]),
            ("Calabresa", &["Calabresa", "Cebola"]),
            ("Baiana", &["Calabresa", "Pimenta"]),
        ],
    ),
    grupo(
        "Pizzas tradicionais 3",
        TipoProduto::Pizza,
        &[
            ("Alho e Óleo", &["Muçarela", "Alho frito"]),
            ("À Moda da Casa", &["Calabresa", "Cebola", "Muçarela", "Catupiry", "Bacon"]),
            ("Atum", &["Atum", "Cebola"]),
            ("Atum 2", &["Atum", "Cebola", "Muçarela", "Catupiry"]),
            ("Baiana 2", &["Calabresa", "Cebola", "Ovo", "Pimenta"]),
            ("Brócolis 2", &["Brócolis", "Muçarela", "Alho frito", "Bacon"]),
            ("Caipira", &["Frango desfiado", "Muçarela", "Catupiry", "Milho"]),
            ("Calabresa 2", &["Calabresa", "Bacon", "Catupiry"]),
            ("Dois Queijos com Bacon", &["Muçarela", "Catupiry", "Bacon"]),
            ("Escarola 2", &["Escarola", "Muçarela", "Alho frito", "Bacon"]),
            ("Frangolli", &["Frango desfiado", "Catupiry", "Muçarela", "Bacon"]),
            ("Portuguesa com Bacon", &["Presunto", "Ovo", "Cebola", "Ervilha", "Milho", "Muçarela", "Bacon"]),
            ("Mista", &["Muçarela", "Bacon", "Milho", "Alho"]),
            ("Três Queijos", &["Muçarela", "Cheddar", "Catupiry"]),
        ],
    ),
    grupo(
        "Pizzas especiais 1",
        TipoProduto::Pizza,
        &[
            ("Brócolis Especial", &["Muçarela", "Brócolis", "Catupiry", "Alho"]),
            ("Jardim Odorico", &["Calabresa", "Muçarela", "Cheddar", "Bacon"]),
            ("Mairiporã", &["Muçarela", "Catupiry", "Alho frito", "Bacon", "Tomate"]),
            ("Palmito", &["Muçarela", "Palmito"]),
            (
                "Portuguesa com Catupiry",
                &["Presunto", "Cebola", "Ovo", "Ervilha", "Milho", "Catupiry", "Bacon"],
            ),
            ("Quatro Queijos", &["Muçarela", "Parmesão", "Catupiry", "Cheddar"]),
        ],
    ),
    grupo(
        "Pizzas especiais 2",
        TipoProduto::Pizza,
        &[("Especial da Casa", &["Muçarela", "Atum", "Cebola", "Brócolis", "Milho", "Catupiry", "Bacon"])],
    ),
    grupo(
        "Pizzas doces 1",
        TipoProduto::Pizza,
        &[
            ("Banana", &["Muçarela", "Banana", "Leite Moça", "Canela"]),
            ("Brigadeiro", &["Brigadeiro de chocolate", "Granulado"]),
            ("Banana com Chocolate", &["Banana", "Chocolate forneável"]),
            ("Churros", &["Doce de leite", "Açúcar de confeiteiro", "Canela"]),
            ("Prestígio", &["Chocolate ao leite", "Coco ralado"]),
            ("Romeu e Julieta", &["Goiabada", "Muçarela"]),
        ],
    ),
    grupo(
        "Pizzas doces 2",
        TipoProduto::Pizza,
        &[
            ("Confetti", &["Chocolate ao leite", "Confetti"]),
            ("Chocolate com Morango", &["Chocolate ao leite", "Morango"]),
            ("Trio Amor", &["Chocolate ao leite", "Chocolate branco", "Morango"]),
        ],
    ),
    grupo(
        "Esfihas salgadas",
        TipoProduto::Esfiha,
        &[
            ("Esfiha de Carne", &["Carne"]),
            ("Esfiha de Carne com Queijo", &["Carne", "Muçarela"]),
            ("Esfiha de Carne com Catupiry", &["Carne", "Catupiry"]),
            ("Esfiha de Carne com Cheddar", &["Carne", "Cheddar"]),
            ("Esfiha de Carne com Queijo e Bacon", &["Carne", "Muçarela", "Bacon"]),
            ("Esfiha de Carne com Catupiry e Bacon", &["Carne", "Catupiry", "Bacon"]),
            ("Esfiha de Carne Seca com Catupiry", &["Carne seca", "Catupiry"]),
            ("Esfiha de Queijo", &["Muçarela"]),
            ("Esfiha de Queijo com Milho", &["Muçarela", "Milho"]),
            ("Esfiha de Queijo com Bacon", &["Muçarela", "Bacon"]),
            ("Esfiha de Queijo com Milho e Bacon", &["Muçarela", "Milho", "Bacon"]),
            ("Esfiha Dois Queijos", &["Muçarela", "Catupiry"]),
            ("Esfiha Dois Queijos com Alho Frito", &["Muçarela", "Catupiry", "Alho frito"]),
            ("Esfiha Dois Queijos com Bacon", &["Muçarela", "Catupiry", "Bacon"]),
            ("Esfiha Três Queijos", &["Muçarela", "Cheddar", "Catupiry"]),
            ("Esfiha Quatro Queijos", &["Muçarela", "Catupiry", "Cheddar", "Parmesão"]),
            ("Esfiha de Catupiry", &["Catupiry"]),
            ("Esfiha de Catupiry com Bacon", &["Catupiry", "Bacon"]),
            ("Esfiha de Catupiry com Milho", &["Catupiry", "Milho"]),
            ("Esfiha de Catupiry com Milho e Bacon", &["Catupiry", "Milho", "Bacon"]),
            ("Esfiha de Frango com Queijo", &["Frango desfiado", "Muçarela"]),
            ("Esfiha de Frango com Catupiry", &["Frango desfiado", "Catupiry"]),
            ("Esfiha de Frango com Catupiry e Bacon", &["Frango desfiado", "Catupiry", "Bacon"]),
            (
                "Esfiha de Frango com Catupiry e Batata Palha",
                &["Frango desfiado", "Catupiry", "Batata palha"],
            ),
            ("Esfiha de Frango com Cheddar", &["Frango desfiado", "Cheddar"]),
            ("Esfiha de Frango com Queijo e Bacon", &["Frango desfiado", "Muçarela", "Bacon"]),
            ("Esfiha de Calabresa", &["Calabresa"]),
            ("Esfiha de Calabresa com Cebola", &["Calabresa", "Cebola"]),
            ("Esfiha de Calabresa com Queijo", &["Calabresa", "Muçarela"]),
            ("Esfiha de Calabresa com Catupiry", &["Calabresa", "Catupiry"]),
            ("Esfiha de Calabresa com Cheddar", &["Calabresa", "Cheddar"]),
            ("Esfiha de Calabresa com Cebola e Queijo", &["Calabresa", "Cebola", "Muçarela"]),
            ("Esfiha de Calabresa com Salada e Queijo", &["Calabresa", "Salada", "Muçarela"]),
            ("Esfiha Bauru", &["Presunto", "Muçarela", "Tomate"]),
            ("Esfiha Bauru 2", &["Presunto", "Muçarela", "Catupiry", "Tomate"]),
            ("Esfiha Baiana", &["Calabresa", "Ovo", "Cebola", "Pimenta"]),
            ("Esfiha Baiana 2", &["Calabresa", "Ovo", "Cebola", "Pimenta", "Muçarela"]),
            ("Esfiha de Escarola com Catupiry", &["Escarola", "Catupiry"]),
            ("Esfiha de Escarola com Queijo", &["Escarola", "Muçarela"]),
            ("Esfiha de Escarola com Queijo e Bacon", &["Escarola", "Muçarela", "Bacon"]),
            ("Esfiha de Escarola com Catupiry e Bacon", &["Escarola", "Catupiry", "Bacon"]),
            ("Esfiha de Palmito com Queijo", &["Palmito", "Muçarela"]),
            ("Esfiha de Palmito com Catupiry", &["Palmito", "Catupiry"]),
            ("Esfiha de Palmito com Catupiry e Bacon", &["Palmito", "Catupiry", "Bacon"]),
            ("Esfiha de Palmito com Queijo e Bacon", &["Palmito", "Muçarela", "Bacon"]),
            ("Esfiha de Brócolis com Catupiry", &["Brócolis", "Catupiry"]),
            ("Esfiha de Brócolis com Queijo", &["Brócolis", "Muçarela"]),
            ("Esfiha de Brócolis com Catupiry e Bacon", &["Brócolis", "Catupiry", "Bacon"]),
            ("Esfiha de Brócolis com Queijo e Bacon", &["Brócolis", "Muçarela", "Bacon"]),
            (
                "Esfiha de Brócolis com Catupiry, Bacon e Alho Frito",
                &["Brócolis", "Catupiry", "Bacon", "Alho frito"],
            ),
            (
                "Esfiha de Brócolis com Queijo, Bacon e Alho Frito",
                &["Brócolis", "Muçarela", "Bacon", "Alho frito"],
            ),
            ("Esfiha de Atum com Cebola", &["Atum", "Cebola"]),
            ("Esfiha de Atum com Cheddar", &["Atum", "Cheddar"]),
            ("Esfiha de Atum com Queijo", &["Atum", "Muçarela"]),
            ("Esfiha de Atum com Catupiry", &["Atum", "Catupiry"]),
            ("Esfiha de Atum com Queijo e Bacon", &["Atum", "Muçarela", "Bacon"]),
            ("Esfiha de Atum com Catupiry e Bacon", &["Atum", "Catupiry", "Bacon"]),
            ("Esfiha Atum Especial", &["Atum", "Cebola", "Muçarela", "Catupiry", "Bacon"]),
            ("Esfiha Pizza", &["Muçarela", "Tomate", "Orégano"]),
            ("Esfiha do Chefe", &["Presunto", "Milho", "Ovo", "Muçarela", "Bacon"]),
            ("Esfiha da Casa", &["Calabresa", "Muçarela", "Catupiry", "Bacon"]),
            ("Esfiha Portuguesa", &["Presunto", "Cebola", "Ovo", "Ervilha", "Milho", "Muçarela"]),
            (
                "Esfiha Portuguesa com Catupiry",
                &["Presunto", "Cebola", "Ovo", "Ervilha", "Milho", "Catupiry", "Bacon"],
            ),
        ],
    ),
    grupo(
        "Esfihas doces",
        TipoProduto::Esfiha,
        &[
            ("Esfiha de Banana", &["Banana", "Leite Moça", "Canela"]),
            ("Esfiha Banana Nevada", &["Banana", "Muçarela", "Chocolate branco", "Açúcar caramelizado"]),
            ("Esfiha de Brigadeiro", &["Brigadeiro de chocolate", "Granulado"]),
            ("Esfiha de Chocolate ao Leite", &["Chocolate ao leite"]),
            ("Esfiha de Chocolate Branco", &["Chocolate branco"]),
            ("Esfiha de Chocolate ao Leite com Confetti", &["Chocolate ao leite", "Confetti"]),
            ("Esfiha de Chocolate Branco com Confetti", &["Chocolate branco", "Confetti"]),
            ("Esfiha de Chocolate com Banana", &["Chocolate ao leite", "Banana"]),
            ("Esfiha de Chocolate com Morango", &["Chocolate ao leite", "Morango"]),
            ("Esfiha de Churros", &["Doce de leite", "Açúcar de confeiteiro", "Canela"]),
            ("Esfiha de Doce de Leite com Morango", &["Doce de leite", "Morango"]),
            ("Esfiha de Doce de Leite com Banana", &["Doce de leite", "Banana"]),
            ("Esfiha de Doce de Leite com Coco", &["Doce de leite", "Coco ralado"]),
            ("Esfiha de Chocolate ao Leite com KitKat", &["Chocolate ao leite", "KitKat"]),
            ("Esfiha de Chocolate Branco com KitKat", &["Chocolate branco", "KitKat"]),
            ("Esfiha de Prestígio", &["Chocolate ao leite", "Coco ralado"]),
            ("Esfiha Romeu e Julieta", &["Goiabada", "Muçarela"]),
        ],
    ),
    grupo(
        "Esfihas doces meio a meio",
        TipoProduto::Esfiha,
        &[
            ("Esfiha Trio Amor", &["Chocolate ao leite", "Chocolate branco", "Morango"]),
            ("Esfiha Choco Duplos", &["Chocolate ao leite", "Chocolate branco", "Morango", "Confetti"]),
        ],
    ),
    grupo(
        "Bebidas",
        TipoProduto::Bebida,
        &[
            ("Sprite 200 mL", &[]),
            ("Guaraná Antarctica 200 mL", &[]),
            ("Coca-Cola 1 L", &[]),
            ("Coca-Cola Zero 1 L", &[]),
            ("Dolly Guaraná 2 L", &[]),
            ("Dolly Limão 2 L", &[]),
            ("Sukita Laranja 2 L", &[]),
            ("Coca-Cola 2 L", &[]),
            ("Coca-Cola Zero 2 L", &[]),
            ("Coca-Cola Zero 2,5 L", &[]),
        ],
    ),
    Grupo {
        categoria: "Bebidas alcoólicas",
        tipo: TipoProduto::Bebida,
        alcoolica: true,
        itens: &[("Cerveja Itaipava", &[]), ("Cerveja Skol", &[])],
    },
];

impl Aplicacao {
    /// Acrescenta o que ainda não existe; nada do que já está cadastrado muda.
    /// Pode ser repetido sem criar cadastros em dobro.
    pub fn carregar_cardapio_do_panfleto(&mut self) -> Resultado<CardapioCarregado> {
        let mut novos = CardapioCarregado::default();
        let mut insumos: HashMap<String, Id> =
            self.insumos()?.into_iter().map(|i| (normalizar(&i.nome), i.id)).collect();
        for (categoria, unidade, nomes) in INGREDIENTES {
            for nome in *nomes {
                self.insumo_do_panfleto(&mut insumos, &mut novos, nome, categoria, *unidade)?;
            }
        }

        let tipos: HashMap<Id, TipoProduto> =
            self.categorias_produto()?.into_iter().map(|c| (c.id, c.tipo)).collect();
        let existentes: Vec<(String, Option<TipoProduto>)> = self
            .produtos()?
            .iter()
            .map(|p| (normalizar(&p.produto.nome), tipos.get(&p.produto.categoria_id).copied()))
            .collect();
        for g in GRUPOS {
            let mut categoria = None;
            for (nome, ingredientes) in g.itens {
                // "Calabresa" pode ser pizza e outra coisa; só conta como repetido no mesmo tipo.
                if existentes.contains(&(normalizar(nome), Some(g.tipo))) {
                    continue;
                }
                let categoria_id = match categoria {
                    Some(id) => id,
                    None => *categoria.insert(self.criar_categoria_produto(&CategoriaProduto {
                        id: NOVO,
                        nome: g.categoria.to_owned(),
                        tipo: g.tipo,
                        bebida_alcoolica: g.alcoolica,
                    })?),
                };
                let mut ficha = Vec::new();
                if g.tipo == TipoProduto::Bebida {
                    // Cada bebida vendida é uma garrafa ou lata: aqui a quantidade é certa.
                    let id = self.insumo_do_panfleto(
                        &mut insumos,
                        &mut novos,
                        nome,
                        "Bebida",
                        UnidadeExibicao::Unidade,
                    )?;
                    ficha.push(FichaItem {
                        componente: Componente::Insumo(id),
                        quantidade: Quantidade::unidades(1),
                    });
                }
                for ingrediente in *ingredientes {
                    let Some(&id) = insumos.get(&normalizar(ingrediente)) else {
                        return invalido(format!(
                            "O ingrediente {ingrediente} não está na lista do cardápio."
                        ));
                    };
                    ficha
                        .push(FichaItem { componente: Componente::Insumo(id), quantidade: Quantidade::ZERO });
                }
                self.salvar_produto(&Produto {
                    id: NOVO,
                    nome: (*nome).to_owned(),
                    categoria_id,
                    tamanho: String::new(),
                    margem_desejada: Percentual::de_centesimos(6000),
                    preco_venda: Dinheiro::ZERO,
                    preco_manual: false,
                    custo_revisado: CustoUnitario::ZERO,
                    ativo: true,
                    ficha,
                })?;
                novos.produtos += 1;
            }
        }
        Ok(novos)
    }

    fn insumo_do_panfleto(
        &mut self,
        existentes: &mut HashMap<String, Id>,
        novos: &mut CardapioCarregado,
        nome: &str,
        categoria: &str,
        unidade: UnidadeExibicao,
    ) -> Resultado<Id> {
        if let Some(&id) = existentes.get(&normalizar(nome)) {
            return Ok(id);
        }
        let categoria_id = self.criar_item_da_lista(Lista::CategoriaInsumo, categoria)?;
        let id = self.salvar_insumo(&Insumo {
            id: NOVO,
            nome: nome.to_owned(),
            categoria_id,
            unidade,
            fator_conversao: unidade.fator_fixo().unwrap_or(1),
            custo_medio: CustoUnitario::ZERO,
            custo_ultima_compra: CustoUnitario::ZERO,
            estoque_atual: Quantidade::ZERO,
            estoque_minimo: Quantidade::ZERO,
            fornecedor_id: None,
            ativo: true,
        })?;
        existentes.insert(normalizar(nome), id);
        novos.insumos += 1;
        Ok(id)
    }
}
