use super::Id;
use super::dinheiro::Dinheiro;
use super::percentual::Percentual;
use super::quantidade::{CustoUnitario, Quantidade};

enum_codigo! {
    TipoProduto {
        Pizza => "pizza", "Pizza";
        Esfiha => "esfiha", "Esfiha";
        Bebida => "bebida", "Bebida";
        Combo => "combo", "Combo";
        Outro => "outro", "Outro";
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoriaProduto {
    pub id: Id,
    pub nome: String,
    pub tipo: TipoProduto,
    pub bebida_alcoolica: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Produto {
    pub id: Id,
    pub nome: String,
    pub categoria_id: Id,
    pub tamanho: String,
    /// Margem sobre o preço de venda.
    pub margem_desejada: Percentual,
    pub preco_venda: Dinheiro,
    /// Verdadeiro quando o usuário fixou o preço em vez de seguir o sugerido.
    pub preco_manual: bool,
    pub custo_revisado: CustoUnitario,
    pub ativo: bool,
    pub ficha: Vec<FichaItem>,
}

/// Do que o produto é feito: matéria-prima ou outro produto (combos).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Componente {
    Insumo(Id),
    Produto(Id),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FichaItem {
    pub componente: Componente,
    pub quantidade: Quantidade,
}

impl Produto {
    /// "Calabresa (Grande)".
    pub fn nome_completo(&self) -> String {
        if self.tamanho.is_empty() { self.nome.clone() } else { format!("{} ({})", self.nome, self.tamanho) }
    }
}
