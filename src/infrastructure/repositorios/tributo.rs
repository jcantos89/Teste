use rusqlite::{Connection, params};

use super::listar as consultar;
use crate::domain::imposto::{RegimeTributario, TributoConfig};
use crate::domain::{Id, NOVO};
use crate::erro::Resultado;

pub fn listar(conexao: &Connection, regime: RegimeTributario) -> Resultado<Vec<TributoConfig>> {
    consultar(
        conexao,
        "SELECT id, regime, codigo, aliquota, base_percentual, reducao, valor_fixo, vigencia_inicio,
                vigencia_fim, confirmado, ativo
           FROM tributo_config WHERE regime = ?1
          ORDER BY (SELECT min(t.id) FROM tributo_config t
                     WHERE t.regime = tributo_config.regime AND t.codigo = tributo_config.codigo),
                   vigencia_inicio",
        params![regime],
        |l| {
            Ok(TributoConfig {
                id: l.get(0)?,
                regime: l.get(1)?,
                codigo: l.get(2)?,
                aliquota: l.get(3)?,
                base_percentual: l.get(4)?,
                reducao: l.get(5)?,
                valor_fixo: l.get(6)?,
                vigencia_inicio: l.get(7)?,
                vigencia_fim: l.get(8)?,
                confirmado: l.get(9)?,
                ativo: l.get(10)?,
            })
        },
    )
}

pub fn salvar(conexao: &Connection, t: &TributoConfig) -> Resultado<Id> {
    if t.id == NOVO {
        conexao.execute(
            "INSERT INTO tributo_config (regime, codigo, aliquota, base_percentual, reducao, valor_fixo,
                                         vigencia_inicio, vigencia_fim, confirmado, ativo)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                t.regime,
                t.codigo,
                t.aliquota,
                t.base_percentual,
                t.reducao,
                t.valor_fixo,
                t.vigencia_inicio,
                t.vigencia_fim,
                t.confirmado,
                t.ativo
            ],
        )?;
        return Ok(conexao.last_insert_rowid());
    }
    conexao.execute(
        "UPDATE tributo_config SET aliquota = ?2, base_percentual = ?3, reducao = ?4, valor_fixo = ?5,
                vigencia_fim = ?6, confirmado = ?7, ativo = ?8
          WHERE id = ?1",
        params![
            t.id,
            t.aliquota,
            t.base_percentual,
            t.reducao,
            t.valor_fixo,
            t.vigencia_fim,
            t.confirmado,
            t.ativo
        ],
    )?;
    Ok(t.id)
}
