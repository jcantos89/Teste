-- Modo "percentual único": o usuário informa um só % sobre o faturamento.
-- O SQLite não altera um CHECK existente, por isso a tabela é recriada.
CREATE TABLE tributo_config_novo (
    id              INTEGER PRIMARY KEY,
    regime          TEXT NOT NULL CHECK (regime IN
                        ('percentual_unico', 'mei', 'simples_nacional', 'lucro_presumido')),
    codigo          TEXT NOT NULL CHECK (codigo IN
                        ('UNICO', 'DAS', 'ISS', 'ICMS', 'PIS', 'COFINS', 'CBS', 'IBS', 'IRPJ', 'CSLL')),
    -- NULL = ainda não informada; a interface avisa em vez de calcular zero.
    aliquota        INTEGER CHECK (aliquota BETWEEN 0 AND 10000),
    base_percentual INTEGER NOT NULL DEFAULT 10000 CHECK (base_percentual BETWEEN 0 AND 10000),
    reducao         INTEGER NOT NULL DEFAULT 0 CHECK (reducao BETWEEN 0 AND 10000),
    valor_fixo      INTEGER NOT NULL DEFAULT 0 CHECK (valor_fixo >= 0),
    vigencia_inicio TEXT NOT NULL CHECK (vigencia_inicio IS date(vigencia_inicio)),
    vigencia_fim    TEXT CHECK (vigencia_fim IS date(vigencia_fim)),
    confirmado      INTEGER NOT NULL DEFAULT 0 CHECK (confirmado IN (0, 1)),
    ativo           INTEGER NOT NULL DEFAULT 1 CHECK (ativo IN (0, 1)),
    CHECK (vigencia_fim IS NULL OR vigencia_fim >= vigencia_inicio),
    UNIQUE (regime, codigo, vigencia_inicio)
) STRICT;

INSERT INTO tributo_config_novo
    (id, regime, codigo, aliquota, base_percentual, reducao, valor_fixo, vigencia_inicio, vigencia_fim, confirmado, ativo)
SELECT id, regime, codigo, aliquota, base_percentual, reducao, valor_fixo, vigencia_inicio, vigencia_fim, confirmado, ativo
  FROM tributo_config;
DROP TABLE tributo_config;
ALTER TABLE tributo_config_novo RENAME TO tributo_config;

-- Quem usa o Simples com uma alíquota só passa para o modo novo com o mesmo %,
-- sem mudar nenhum valor já mostrado. Os demais continuam como estão.
INSERT INTO tributo_config (regime, codigo, aliquota, vigencia_inicio, confirmado)
SELECT 'percentual_unico', 'UNICO', min(aliquota), min(vigencia_inicio), min(confirmado)
  FROM tributo_config
 WHERE regime = 'simples_nacional'
HAVING count(*) = 1 AND min(ativo) = 1 AND min(valor_fixo) = 0
   AND min(base_percentual) = 10000 AND min(reducao) = 0 AND min(aliquota) IS NOT NULL;

UPDATE configuracao SET valor = 'percentual_unico'
 WHERE chave = 'regime_tributario' AND valor = 'simples_nacional'
   AND EXISTS (SELECT 1 FROM tributo_config WHERE regime = 'percentual_unico');

INSERT INTO tributo_config (regime, codigo, vigencia_inicio)
SELECT 'percentual_unico', 'UNICO', '2000-01-01'
 WHERE NOT EXISTS (SELECT 1 FROM tributo_config WHERE regime = 'percentual_unico');
