//! Custo pela ficha técnica, preço sugerido e margem.

use std::collections::{BTreeMap, HashMap};

use super::Id;
use super::dinheiro::Dinheiro;
use super::insumo::Insumo;
use super::numero::multiplicar_dividir;
use super::percentual::Percentual;
use super::produto::{Componente, FichaItem, Produto};
use super::quantidade::{CustoUnitario, Quantidade};
use crate::erro::ErroPreco;

/// Variação de custo a partir da qual vale a pena rever o preço: 1%.
/// Abaixo disso, a média ponderada geraria um aviso a cada compra.
const VARIACAO_RELEVANTE: i64 = 100;

/// Média entre o que há em estoque e o que está chegando.
/// `None` se a quantidade comprada não for positiva.
pub fn custo_medio_ponderado(
    estoque: Quantidade,
    custo_atual: CustoUnitario,
    comprado: Quantidade,
    total: Dinheiro,
) -> Option<CustoUnitario> {
    if estoque <= Quantidade::ZERO {
        return CustoUnitario::da_compra(total, comprado);
    }
    let quantidade = i128::from(estoque.milesimos()) + i128::from(comprado.milesimos());
    if comprado <= Quantidade::ZERO {
        return None;
    }
    let valor = valor_em_estoque(estoque, custo_atual) + valor_da_compra(total);
    dividir(valor, quantidade)
}

/// Desfaz a média ao cancelar uma compra. Se o que sobra não permite a conta
/// (estoque já consumido, por exemplo), mantém o custo atual.
pub fn custo_medio_sem_compra(
    estoque: Quantidade,
    custo_atual: CustoUnitario,
    comprado: Quantidade,
    total: Dinheiro,
) -> CustoUnitario {
    let quantidade = i128::from(estoque.milesimos()) - i128::from(comprado.milesimos());
    let valor = valor_em_estoque(estoque, custo_atual) - valor_da_compra(total);
    if quantidade <= 0 || valor <= 0 {
        return custo_atual;
    }
    dividir(valor, quantidade).unwrap_or(custo_atual)
}

// Valores em milésimos de unidade × milionésimos de real.
fn valor_em_estoque(quantidade: Quantidade, custo: CustoUnitario) -> i128 {
    i128::from(quantidade.milesimos()) * i128::from(custo.milionesimos())
}

fn valor_da_compra(total: Dinheiro) -> i128 {
    i128::from(total.centavos()) * 10_000_000
}

fn dividir(valor: i128, quantidade: i128) -> Option<CustoUnitario> {
    i64::try_from((valor + quantidade / 2) / quantidade).ok().map(CustoUnitario::de_milionesimos)
}

/// Preço em que `margem` é a parte do preço que sobra depois do custo.
pub fn preco_sugerido(custo: CustoUnitario, margem: Percentual) -> Result<Dinheiro, ErroPreco> {
    if margem < Percentual::ZERO || margem >= Percentual::CEM {
        return Err(ErroPreco::MargemInvalida);
    }
    // Milionésimos → centavos divide por 10.000, que cancela a escala do percentual.
    multiplicar_dividir(custo.milionesimos(), 1, Percentual::CEM.centesimos() - margem.centesimos())
        .map(Dinheiro::de_centavos)
        .ok_or(ErroPreco::MargemInvalida)
}

/// Parte do preço que sobra depois do custo; `None` se não houver preço.
pub fn margem_real(custo: CustoUnitario, preco: Dinheiro) -> Option<Percentual> {
    let preco_milionesimos = preco.centavos().checked_mul(10_000)?;
    multiplicar_dividir(preco_milionesimos.checked_sub(custo.milionesimos())?, 1, preco.centavos())
        .map(Percentual::de_centesimos)
}

pub fn custo_mudou(revisado: CustoUnitario, atual: CustoUnitario) -> bool {
    let diferenca = (atual.milionesimos() - revisado.milionesimos()).abs();
    i128::from(diferenca) * 10_000
        >= i128::from(revisado.milionesimos().max(1)) * i128::from(VARIACAO_RELEVANTE)
        && diferenca > 0
}

/// Tudo o que é preciso para calcular o custo de qualquer produto.
#[derive(Debug, Clone, Default)]
pub struct TabelaDeCustos {
    insumos: HashMap<Id, CustoUnitario>,
    fichas: HashMap<Id, Vec<FichaItem>>,
}

impl TabelaDeCustos {
    pub fn nova(insumos: &[Insumo], produtos: &[Produto]) -> Self {
        Self {
            insumos: insumos.iter().map(|i| (i.id, i.custo_medio)).collect(),
            fichas: produtos.iter().map(|p| (p.id, p.ficha.clone())).collect(),
        }
    }

    /// Custo de uma unidade do produto, que pode ainda não ter sido salvo.
    pub fn custo(&self, produto: Id, ficha: &[FichaItem]) -> Result<CustoUnitario, ErroPreco> {
        self.somar(ficha, &mut vec![produto])
    }

    /// Verdadeiro se falta informar a quantidade de algum item, inclusive nos
    /// produtos que compõem um combo. Só chame depois de [`Self::custo`] confirmar que não há ciclo.
    pub fn receita_incompleta(&self, ficha: &[FichaItem]) -> bool {
        ficha.iter().any(|i| {
            i.quantidade == Quantidade::ZERO
                || match i.componente {
                    Componente::Insumo(_) => false,
                    Componente::Produto(id) => {
                        self.fichas.get(&id).is_some_and(|f| self.receita_incompleta(f))
                    }
                }
        })
    }

    pub fn custo_componente(&self, componente: Componente) -> Result<CustoUnitario, ErroPreco> {
        self.custo_de(componente, &mut Vec::new())
    }

    /// Soma em `total` os insumos gastos para produzir a quantidade informada,
    /// abrindo os produtos que são feitos de outros produtos.
    pub fn consumo(
        &self,
        componente: Componente,
        quantidade: Quantidade,
        total: &mut BTreeMap<Id, Quantidade>,
    ) -> Result<(), ErroPreco> {
        // Primeiro confere ciclos, para a recursão abaixo sempre terminar.
        self.custo_componente(componente)?;
        self.consumir(componente, quantidade, total)
    }

    fn consumir(
        &self,
        componente: Componente,
        quantidade: Quantidade,
        total: &mut BTreeMap<Id, Quantidade>,
    ) -> Result<(), ErroPreco> {
        match componente {
            Componente::Insumo(id) => {
                let gasto = total.entry(id).or_default();
                *gasto = gasto
                    .milesimos()
                    .checked_add(quantidade.milesimos())
                    .map(Quantidade::de_milesimos)
                    .ok_or(ErroPreco::CustoAltoDemais)?;
            }
            Componente::Produto(id) => {
                for item in self.fichas.get(&id).ok_or(ErroPreco::ItemInexistente)? {
                    let parte =
                        multiplicar_dividir(item.quantidade.milesimos(), quantidade.milesimos(), 1000)
                            .map(Quantidade::de_milesimos)
                            .ok_or(ErroPreco::CustoAltoDemais)?;
                    self.consumir(item.componente, parte, total)?;
                }
            }
        }
        Ok(())
    }

    fn somar(&self, ficha: &[FichaItem], caminho: &mut Vec<Id>) -> Result<CustoUnitario, ErroPreco> {
        let mut total = 0_i64;
        for item in ficha {
            let custo = self.custo_de(item.componente, caminho)?;
            total = multiplicar_dividir(custo.milionesimos(), item.quantidade.milesimos(), 1000)
                .and_then(|parcela| total.checked_add(parcela))
                .ok_or(ErroPreco::CustoAltoDemais)?;
        }
        Ok(CustoUnitario::de_milionesimos(total))
    }

    fn custo_de(&self, componente: Componente, caminho: &mut Vec<Id>) -> Result<CustoUnitario, ErroPreco> {
        match componente {
            Componente::Insumo(id) => self.insumos.get(&id).copied().ok_or(ErroPreco::ItemInexistente),
            Componente::Produto(id) => {
                if caminho.contains(&id) {
                    return Err(ErroPreco::Ciclo);
                }
                let ficha = self.fichas.get(&id).ok_or(ErroPreco::ItemInexistente)?;
                caminho.push(id);
                let custo = self.somar(ficha, caminho);
                caminho.pop();
                custo
            }
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    const fn reais(centavos: i64) -> Dinheiro {
        Dinheiro::de_centavos(centavos)
    }
    fn gramas(g: i64) -> Quantidade {
        Quantidade::de_milesimos(g * 1000)
    }
    fn custo(milionesimos: i64) -> CustoUnitario {
        CustoUnitario::de_milionesimos(milionesimos)
    }
    fn item(componente: Componente, quantidade: Quantidade) -> FichaItem {
        FichaItem { componente, quantidade }
    }

    #[test]
    fn media_ponderada_considera_o_estoque() {
        // 10 kg a R$ 30/kg + 10 kg a R$ 40/kg = R$ 35/kg.
        let media = custo_medio_ponderado(gramas(10_000), custo(30_000), gramas(10_000), reais(40_000));
        assert_eq!(media, Some(custo(35_000)));
        // Sem estoque (ou negativo), vale só a compra.
        for estoque in [gramas(0), gramas(-500)] {
            let media = custo_medio_ponderado(estoque, custo(30_000), gramas(10_000), reais(40_000));
            assert_eq!(media, Some(custo(40_000)));
        }
        assert_eq!(custo_medio_ponderado(gramas(1), custo(1), gramas(0), reais(1)), None);
    }

    #[test]
    fn cancelar_compra_desfaz_a_media() {
        let sem = |estoque, atual| custo_medio_sem_compra(estoque, atual, gramas(10_000), reais(40_000));
        assert_eq!(sem(gramas(20_000), custo(35_000)), custo(30_000));
        // Já consumido: não há o que recalcular.
        assert_eq!(sem(gramas(4_000), custo(35_000)), custo(35_000));
    }

    #[test]
    fn preco_sugerido_usa_margem_sobre_o_preco() {
        let custo = custo(20_000_000); // R$ 20,00
        assert_eq!(preco_sugerido(custo, Percentual::de_centesimos(6000)), Ok(reais(5000)));
        assert_eq!(preco_sugerido(custo, Percentual::ZERO), Ok(reais(2000)));
        assert_eq!(preco_sugerido(custo, Percentual::CEM), Err(ErroPreco::MargemInvalida));
        assert_eq!(margem_real(custo, reais(5000)), Some(Percentual::de_centesimos(6000)));
        // Vender abaixo do custo dá margem negativa.
        assert_eq!(margem_real(custo, reais(1000)), Some(Percentual::de_centesimos(-10_000)));
        assert_eq!(margem_real(custo, Dinheiro::ZERO), None);
    }

    #[test]
    fn combo_soma_produtos_e_insumos() {
        let tabela = TabelaDeCustos {
            insumos: HashMap::from([(1, custo(40_000)), (2, custo(1_500_000))]),
            fichas: HashMap::from([(10, vec![item(Componente::Insumo(1), gramas(300))])]),
        };
        // Pizza: 300 g × R$ 0,04 = R$ 12,00. Combo: 2 pizzas + 1 caixa de R$ 1,50.
        let ficha = [
            item(Componente::Produto(10), Quantidade::de_milesimos(2000)),
            item(Componente::Insumo(2), Quantidade::de_milesimos(1000)),
        ];
        assert_eq!(tabela.custo(11, &ficha), Ok(custo(25_500_000)));
    }

    #[test]
    fn consumo_abre_o_combo_ate_os_insumos() {
        let tabela = TabelaDeCustos {
            insumos: HashMap::from([(1, custo(1)), (2, custo(1))]),
            fichas: HashMap::from([
                (
                    10,
                    vec![item(Componente::Insumo(1), gramas(300)), item(Componente::Insumo(2), gramas(100))],
                ),
                (11, vec![item(Componente::Produto(10), gramas(2)), item(Componente::Insumo(1), gramas(50))]),
            ]),
        };
        let mut total = BTreeMap::new();
        tabela.consumo(Componente::Produto(11), Quantidade::unidades(3), &mut total).unwrap();
        // 3 combos × (2 pizzas × 300 g + 50 g) e 3 × 2 × 100 g.
        assert_eq!(total, BTreeMap::from([(1, gramas(1950)), (2, gramas(600))]));
        // Meia pizza gasta metade.
        let mut meia = BTreeMap::new();
        tabela.consumo(Componente::Produto(10), Quantidade::de_milesimos(500), &mut meia).unwrap();
        assert_eq!(meia[&1], gramas(150));
    }

    #[test]
    fn ciclo_entre_produtos_e_recusado() {
        let um = Quantidade::de_milesimos(1000);
        let tabela = TabelaDeCustos {
            insumos: HashMap::new(),
            fichas: HashMap::from([(1, vec![item(Componente::Produto(2), um)]), (2, vec![])]),
        };
        assert_eq!(tabela.custo(2, &[item(Componente::Produto(1), um)]), Err(ErroPreco::Ciclo));
        assert_eq!(tabela.custo(2, &[item(Componente::Produto(2), um)]), Err(ErroPreco::Ciclo));
        assert_eq!(tabela.custo(3, &[item(Componente::Produto(1), um)]), Ok(CustoUnitario::ZERO));
    }

    #[test]
    fn so_avisa_de_variacao_relevante() {
        assert!(!custo_mudou(custo(1_000_000), custo(1_005_000)));
        assert!(custo_mudou(custo(1_000_000), custo(1_010_000)));
        assert!(custo_mudou(custo(1_000_000), custo(900_000)));
        assert!(custo_mudou(custo(0), custo(5)));
        assert!(!custo_mudou(custo(0), custo(0)));
    }
}
