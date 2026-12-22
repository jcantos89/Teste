//! Regras garantidas pelo próprio banco, em um arquivo temporário real.

use std::fs;
use std::path::Path;

use pizzaria_gestor::application::Aplicacao;
use pizzaria_gestor::config::Pastas;
use pizzaria_gestor::domain::EnumCodigo;
use pizzaria_gestor::domain::configuracao::Tema;
use pizzaria_gestor::erro::ErroApp;
use pizzaria_gestor::infrastructure::conexao::{abrir, abrir_em_memoria};
use rusqlite::Connection;

fn banco() -> Connection {
    let conexao = abrir_em_memoria().unwrap();
    conexao
        .execute_batch(
            "INSERT INTO insumo (id, nome, categoria_id, unidade_exibicao, unidade_base, fator_conversao)
                 VALUES (1, 'Muçarela', 3, 'kg', 'g', 1000);
             INSERT INTO produto (id, nome, categoria_id) VALUES (1, 'Pizza', 1), (2, 'Refrigerante', 3);
             INSERT INTO cliente (id, nome) VALUES (1, 'Ana');
             INSERT INTO funcionario (id, nome, vinculo) VALUES (1, 'Beto', 'clt');",
        )
        .unwrap();
    conexao
}

fn numero(conexao: &Connection, sql: &str) -> i64 {
    conexao.query_row(sql, [], |linha| linha.get(0)).unwrap()
}

#[track_caller]
fn recusa(conexao: &Connection, sql: &str, motivo: &str) {
    let erro = conexao.execute(sql, []).expect_err(sql).to_string();
    assert!(erro.contains(motivo), "esperava \"{motivo}\", veio \"{erro}\"");
}

#[test]
fn cria_pasta_com_acentos_e_reabre_sem_perder_dados() {
    let raiz = tempfile::tempdir().unwrap();
    let pastas = Pastas::em(&raiz.path().join("Usuário José").join("Minha Loja"));

    let aplicacao = Aplicacao::iniciar(&pastas).unwrap();
    assert_eq!(aplicacao.tema().unwrap(), Tema::Claro);
    aplicacao.salvar_tema(Tema::Escuro).unwrap();
    drop(aplicacao);

    let aplicacao = Aplicacao::iniciar(&pastas).unwrap();
    assert_eq!(aplicacao.tema().unwrap(), Tema::Escuro);
    assert_eq!(aplicacao.nome_estabelecimento().unwrap(), "Minha Pizzaria");
}

#[test]
fn arquivo_que_nao_e_banco_nao_e_sobrescrito() {
    let raiz = tempfile::tempdir().unwrap();
    let caminho = raiz.path().join("pizzaria.db");
    let conteudo = "isto não é um banco de dados ".repeat(100);
    fs::write(&caminho, &conteudo).unwrap();
    assert!(matches!(abrir(&caminho), Err(ErroApp::BancoInvalido(_))));
    assert_eq!(fs::read_to_string(&caminho).unwrap(), conteudo);
}

#[test]
fn banco_de_versao_mais_nova_e_recusado() {
    let raiz = tempfile::tempdir().unwrap();
    let caminho = raiz.path().join("pizzaria.db");
    abrir(&caminho).unwrap().pragma_update(None, "user_version", 999).unwrap();
    assert!(matches!(abrir(&caminho), Err(ErroApp::BancoMaisNovo)));
}

#[test]
fn fechado_o_programa_resta_um_unico_arquivo_com_os_dados() {
    let raiz = tempfile::tempdir().unwrap();
    let caminho = raiz.path().join("pizzaria.db");
    drop(abrir(&caminho).unwrap());
    let sobras = |p: &Path| fs::metadata(p).map(|m| m.len()).unwrap_or(0);
    assert_eq!(sobras(&raiz.path().join("pizzaria.db-wal")), 0);
    assert_eq!(sobras(&raiz.path().join("pizzaria.db-journal")), 0);
}

#[test]
fn estoque_acompanha_os_movimentos_e_o_extrato_e_imutavel() {
    let c = banco();
    c.execute_batch(
        "INSERT INTO movimento_estoque (insumo_id, data_hora, tipo, quantidade) VALUES
             (1, '2026-12-01 10:00:00', 'entrada', 5000000),
             (1, '2026-12-01 19:00:00', 'saida', -1200000),
             (1, '2026-12-01 19:05:00', 'estorno', 200000);",
    )
    .unwrap();
    assert_eq!(numero(&c, "SELECT estoque_atual FROM insumo WHERE id = 1"), 4_000_000);
    recusa(&c, "UPDATE movimento_estoque SET quantidade = 1", "não pode ser alterado");
    recusa(&c, "DELETE FROM movimento_estoque", "não pode ser excluído");
    recusa(
        &c,
        "INSERT INTO movimento_estoque (insumo_id, data_hora, tipo, quantidade)
             VALUES (1, '2026-12-01 10:00:00', 'saida', 10)",
        "CHECK",
    );
}

#[test]
fn ficha_aceita_insumo_ou_produto_mas_nao_ambos() {
    let c = banco();
    let ficha = |valores: &str| {
        format!("INSERT INTO ficha_item (produto_id, insumo_id, componente_id, quantidade) VALUES {valores}")
    };
    c.execute(&ficha("(1, 1, NULL, 300000), (1, NULL, 2, 1000)"), []).unwrap();
    recusa(&c, &ficha("(2, 1, 1, 1000)"), "CHECK");
    recusa(&c, &ficha("(2, NULL, NULL, 1000)"), "CHECK");
    recusa(&c, &ficha("(2, NULL, 2, 1000)"), "CHECK");
    recusa(&c, &ficha("(1, 1, NULL, 1000)"), "UNIQUE");
    recusa(&c, &ficha("(2, 99, NULL, 1000)"), "FOREIGN KEY");
}

#[test]
fn vendas_exigem_cliente_no_fiado_e_datas_reais() {
    let c = banco();
    let venda = |data: &str, forma: &str| {
        format!("INSERT INTO venda (data_hora, forma_pagamento, total) VALUES ('{data}', '{forma}', 100)")
    };
    c.execute(&venda("2026-12-01 20:00:00", "pix"), []).unwrap();
    recusa(&c, &venda("2026-12-01 20:00:00", "fiado"), "CHECK");
    recusa(&c, &venda("2026-02-30 20:00:00", "pix"), "CHECK");
    recusa(&c, &venda("01/12/2026", "pix"), "CHECK");
    recusa(&c, "UPDATE venda SET status = 'cancelada'", "CHECK");
}

#[test]
fn fluxo_de_caixa_conta_so_o_que_entrou_e_saiu() {
    let c = banco();
    c.execute_batch(
        "INSERT INTO venda (id, data_hora, cliente_id, forma_pagamento, total, status, cancelada_em) VALUES
             (1, '2026-12-01 20:00:00', NULL, 'pix',      5000, 'concluida', NULL),
             (2, '2026-12-01 21:00:00', 1,    'fiado',    8000, 'concluida', NULL),
             (3, '2026-12-01 22:00:00', NULL, 'dinheiro', 9000, 'cancelada', '2026-12-01 22:10:00');
         INSERT INTO recebimento_fiado (venda_id, data, valor, forma_pagamento) VALUES (2, '2026-12-05', 3000, 'pix');
         INSERT INTO receita_manual (categoria_id, data, descricao, valor) VALUES (1, '2026-12-02', 'Festa', 2000);
         INSERT INTO compra (data, total, forma_pagamento, vencimento, pago_em, cancelada_em) VALUES
             ('2026-12-01', 1000, 'pix',    '2026-12-01', '2026-12-01', NULL),
             ('2026-12-01', 7000, 'boleto', '2026-12-30', NULL,         NULL),
             ('2026-12-01', 6000, 'pix',    '2026-12-01', '2026-12-01', '2026-12-02 09:00:00');
         INSERT INTO despesa (categoria_id, descricao, valor, vencimento, pago_em) VALUES
             (1, 'Aluguel', 1500, '2026-12-05', '2026-12-05'),
             (2, 'Energia', 4000, '2026-12-20', NULL);
         INSERT INTO pagamento_funcionario
             (funcionario_id, competencia, data, valor, fgts, inss_patronal, provisao_13)
             VALUES (1, '2026-11', '2026-12-05', 2000, 160, 40, 167);",
    )
    .unwrap();
    // Pix 50 + fiado recebido 30 + festa 20.
    assert_eq!(numero(&c, "SELECT sum(valor) FROM v_fluxo_caixa WHERE tipo = 'entrada'"), 10_000);
    // Compra paga 10 + aluguel 15 + folha com encargos 22, sem a provisão.
    assert_eq!(numero(&c, "SELECT sum(valor) FROM v_fluxo_caixa WHERE tipo = 'saida'"), 4_700);
}

#[test]
fn em_2027_pis_e_cofins_dao_lugar_a_cbs_e_ibs() {
    let c = banco();
    let vigentes = |data: &str| -> String {
        c.query_row(
            "SELECT group_concat(codigo, ',') FROM (
                 SELECT codigo FROM tributo_config
                  WHERE regime = 'lucro_presumido' AND codigo IN ('PIS', 'COFINS', 'CBS', 'IBS')
                    AND ?1 BETWEEN vigencia_inicio AND coalesce(vigencia_fim, '9999-12-31')
                  ORDER BY codigo)",
            [data],
            |linha| linha.get(0),
        )
        .unwrap()
    };
    assert_eq!(vigentes("2026-12-31"), "COFINS,PIS");
    assert_eq!(vigentes("2027-01-01"), "CBS,IBS");
    assert_eq!(numero(&c, "SELECT count(*) FROM tributo_config WHERE confirmado = 1"), 0);
}

/// Os códigos dos enums e os CHECK do SQL são escritos em lugares diferentes.
#[test]
fn enums_do_codigo_e_do_banco_combinam() {
    use pizzaria_gestor::domain::{
        despesa, estoque, funcionario, imposto, insumo, produto, quantidade, venda,
    };

    let c = banco();
    let confere = |tabela: &str, coluna: &str, mut esperados: Vec<&str>| {
        let sql: String =
            c.query_row("SELECT sql FROM sqlite_schema WHERE name = ?1", [tabela], |l| l.get(0)).unwrap();
        let inicio = sql.find(&format!("CHECK ({coluna} IN")).expect(coluna);
        let lista = sql[inicio..].split_once("IN").unwrap().1;
        let lista = &lista[lista.find('(').unwrap() + 1..lista.find(')').unwrap()];
        let mut no_banco: Vec<&str> = lista.split(',').map(|v| v.trim().trim_matches('\'')).collect();
        no_banco.sort_unstable();
        esperados.sort_unstable();
        assert_eq!(no_banco, esperados, "{tabela}.{coluna}");
    };
    macro_rules! confere {
        ($tabela:literal, $coluna:literal, $tipo:ty) => {{
            let codigos: Vec<&str> = <$tipo>::TODOS.iter().map(|v| v.codigo()).collect();
            assert!(codigos.iter().all(|c| <$tipo>::de_codigo(c).is_some()));
            confere($tabela, $coluna, codigos);
        }};
    }
    confere!("insumo", "unidade_exibicao", quantidade::UnidadeExibicao);
    confere!("insumo", "unidade_base", quantidade::UnidadeBase);
    confere!("compra", "forma_pagamento", insumo::FormaPagamentoCompra);
    confere!("categoria_produto", "tipo", produto::TipoProduto);
    confere!("movimento_estoque", "tipo", estoque::TipoMovimento);
    confere!("venda", "forma_pagamento", venda::FormaPagamento);
    confere!("venda", "canal", venda::Canal);
    confere!("funcionario", "vinculo", funcionario::Vinculo);
    confere!("despesa_recorrente", "frequencia", despesa::Frequencia);
    confere!("tributo_config", "regime", imposto::RegimeTributario);
    confere!("tributo_config", "codigo", imposto::CodigoTributo);
}

/// Banco como a versão anterior do programa o deixava.
fn banco_na_versao_3(ajuste: &str) -> (tempfile::TempDir, Pastas) {
    let raiz = tempfile::tempdir().unwrap();
    let c = Connection::open(raiz.path().join("pizzaria.db")).unwrap();
    for sql in [
        include_str!("../migrations/001_inicial.sql"),
        include_str!("../migrations/002_dados_iniciais.sql"),
        include_str!("../migrations/003_cadastros.sql"),
        ajuste,
        "PRAGMA user_version = 3;",
    ] {
        c.execute_batch(sql).unwrap();
    }
    let pastas = Pastas::em(raiz.path());
    (raiz, pastas)
}

#[test]
fn atualizar_o_banco_nao_muda_os_impostos_do_usuario() {
    let vigente = |ajuste: &str| {
        let (_raiz, pastas) = banco_na_versao_3(ajuste);
        let app = Aplicacao::iniciar(&pastas).unwrap();
        let t = app.tributos().unwrap();
        (app.regime().unwrap().codigo(), t.len(), t[0].aliquota.map(|a| a.centesimos()), t[0].confirmado)
    };
    assert_eq!(
        vigente(
            "UPDATE tributo_config SET aliquota = 532, confirmado = 1 WHERE regime = 'simples_nacional';"
        ),
        ("percentual_unico", 1, Some(532), true)
    );
    // Quem já tem histórico ou outro regime fica como estava.
    assert_eq!(
        vigente(
            "UPDATE tributo_config SET vigencia_fim = '2025-12-31' WHERE regime = 'simples_nacional';
             INSERT INTO tributo_config (regime, codigo, aliquota, vigencia_inicio)
                 VALUES ('simples_nacional', 'DAS', 600, '2026-01-01');"
        ),
        ("simples_nacional", 2, Some(400), false)
    );
    assert_eq!(
        vigente("UPDATE configuracao SET valor = 'lucro_presumido' WHERE chave = 'regime_tributario';").0,
        "lucro_presumido"
    );
}

#[test]
fn atualizar_o_banco_mantem_fichas_clientes_e_vendas() {
    let (raiz, pastas) = banco_na_versao_3(
        "INSERT INTO insumo (nome, categoria_id, unidade_exibicao, unidade_base, fator_conversao)
             VALUES ('Queijo', 1, 'kg', 'g', 1000);
         INSERT INTO produto (nome, categoria_id, preco_venda) VALUES ('Pizza', 1, 5000), ('Combo', 1, 6000);
         INSERT INTO ficha_item (produto_id, insumo_id, componente_id, quantidade)
             VALUES (1, 1, NULL, 300000), (2, NULL, 1, 1000);
         INSERT INTO cliente (nome) VALUES ('Ana');
         INSERT INTO venda (data_hora, cliente_id, forma_pagamento, total)
             VALUES ('2026-01-10 20:00:00', 1, 'pix', 5000);
         INSERT INTO venda_item (venda_id, produto_id, descricao, quantidade, preco_unitario, custo_unitario)
             VALUES (1, 1, 'Pizza', 1000, 5000, 0);",
    );
    let app = Aplicacao::iniciar(&pastas).unwrap();
    let quantidades: Vec<_> = app
        .produtos()
        .unwrap()
        .iter()
        .flat_map(|p| p.produto.ficha.iter().map(|f| f.quantidade.milesimos()).collect::<Vec<_>>())
        .collect();
    assert_eq!(quantidades, [1000, 300_000]);
    assert!(!app.clientes().unwrap()[0].fiel);
    let dia = chrono::NaiveDate::from_ymd_opt(2026, 1, 10).unwrap();
    let venda = app.vendas(dia, dia).unwrap().remove(0);
    assert_eq!((venda.total.centavos(), venda.itens.len(), venda.itens[0].brinde), (5000, 1, false));
    let conexao = Connection::open(raiz.path().join("pizzaria.db")).unwrap();
    assert_eq!(numero(&conexao, "SELECT count(*) FROM pragma_foreign_key_check"), 0);
}
