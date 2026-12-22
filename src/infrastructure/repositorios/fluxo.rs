use chrono::NaiveDate;
use rusqlite::{Connection, params};

use super::listar;
use crate::domain::analise::VendasDaHora;
use crate::domain::dinheiro::Dinheiro;
use crate::domain::financeiro::{Desempenho, Lancamento};
use crate::erro::Resultado;

/// Caixa do período, incluindo as duas datas, somado por dia e categoria.
pub fn lancamentos(conexao: &Connection, de: NaiveDate, ate: NaiveDate) -> Resultado<Vec<Lancamento>> {
    listar(
        conexao,
        "SELECT data, tipo = 'entrada', categoria, sum(valor)
           FROM v_fluxo_caixa WHERE data BETWEEN ?1 AND ?2
          GROUP BY data, tipo, categoria ORDER BY data, tipo, categoria",
        params![de, ate],
        |l| Ok(Lancamento { data: l.get(0)?, entrada: l.get(1)?, categoria: l.get(2)?, valor: l.get(3)? }),
    )
}

/// Vendas concluídas (pagas ou não), outras receitas e custo dos ingredientes, incluindo as duas datas.
pub fn desempenho(conexao: &Connection, de: NaiveDate, ate: NaiveDate) -> Resultado<Desempenho> {
    // Milésimos de unidade × milionésimos de real ÷ 10 milhões = centavos.
    let resultado = conexao.query_row(
        "SELECT (SELECT coalesce(sum(total), 0) FROM venda
                  WHERE status = 'concluida' AND data_hora >= ?1 AND data_hora < date(?2, '+1 day')),
                (SELECT coalesce(sum(valor), 0) FROM receita_manual WHERE data BETWEEN ?1 AND ?2),
                (SELECT (coalesce(sum(i.quantidade * i.custo_unitario), 0) + 5000000) / 10000000
                   FROM venda_item i JOIN venda v ON v.id = i.venda_id
                  WHERE v.status = 'concluida' AND v.data_hora >= ?1 AND v.data_hora < date(?2, '+1 day'))",
        params![de, ate],
        |l| Ok(Desempenho { vendas: l.get(0)?, outras_receitas: l.get(1)?, custo: l.get(2)? }),
    )?;
    Ok(resultado)
}

/// Vendas concluídas do período, incluindo as duas datas, somadas por dia e hora.
pub fn vendas_por_hora(conexao: &Connection, de: NaiveDate, ate: NaiveDate) -> Resultado<Vec<VendasDaHora>> {
    listar(
        conexao,
        "SELECT date(v.data_hora) AS dia, CAST(strftime('%H', v.data_hora) AS INTEGER) AS hora,
                count(*), sum(v.total),
                (sum((SELECT coalesce(sum(i.quantidade * i.custo_unitario), 0)
                        FROM venda_item i WHERE i.venda_id = v.id)) + 5000000) / 10000000
           FROM venda v
          WHERE v.status = 'concluida' AND v.data_hora >= ?1 AND v.data_hora < date(?2, '+1 day')
          GROUP BY dia, hora ORDER BY dia, hora",
        params![de, ate],
        |l| {
            Ok(VendasDaHora {
                data: l.get(0)?,
                hora: l.get(1)?,
                pedidos: l.get(2)?,
                total: l.get(3)?,
                custo: l.get(4)?,
            })
        },
    )
}

/// Valor dos itens vendidos no período por categoria de produto, antes de desconto e entrega.
pub fn vendas_por_categoria(
    conexao: &Connection,
    de: NaiveDate,
    ate: NaiveDate,
) -> Resultado<Vec<(String, Dinheiro)>> {
    listar(
        conexao,
        "SELECT c.nome, (sum(i.quantidade * i.preco_unitario) + 500) / 1000 AS valor
           FROM venda_item i
           JOIN venda v ON v.id = i.venda_id
           JOIN produto p ON p.id = i.produto_id
           JOIN categoria_produto c ON c.id = p.categoria_id
          WHERE v.status = 'concluida' AND v.data_hora >= ?1 AND v.data_hora < date(?2, '+1 day')
          GROUP BY c.id ORDER BY valor DESC, c.id",
        params![de, ate],
        |l| Ok((l.get(0)?, l.get(1)?)),
    )
}
