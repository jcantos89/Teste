-- Convenções (detalhes em docs/schema.md):
--   dinheiro .......... centavos
--   quantidade ........ milésimos da unidade base (g, mL, un)
--   custo unitário .... milionésimos de real por unidade base
--   percentual ........ centésimos de % (18,50% = 1850)
--   data .............. 'AAAA-MM-DD'; data_hora: 'AAAA-MM-DD HH:MM:SS' (hora local)

-- ---------------------------------------------------------------- Insumos
CREATE TABLE fornecedor (
    id          INTEGER PRIMARY KEY,
    nome        TEXT NOT NULL CHECK (trim(nome) <> ''),
    telefone    TEXT NOT NULL DEFAULT '',
    observacoes TEXT NOT NULL DEFAULT '',
    ativo       INTEGER NOT NULL DEFAULT 1 CHECK (ativo IN (0, 1))
) STRICT;

CREATE TABLE categoria_insumo (
    id   INTEGER PRIMARY KEY,
    nome TEXT NOT NULL UNIQUE COLLATE NOCASE CHECK (trim(nome) <> '')
) STRICT;

CREATE TABLE insumo (
    id                  INTEGER PRIMARY KEY,
    nome                TEXT NOT NULL CHECK (trim(nome) <> ''),
    categoria_id        INTEGER NOT NULL REFERENCES categoria_insumo(id),
    unidade_exibicao    TEXT NOT NULL CHECK (unidade_exibicao IN ('kg', 'g', 'L', 'mL', 'un', 'cx')),
    unidade_base        TEXT NOT NULL CHECK (unidade_base IN ('g', 'mL', 'un')),
    -- Quantas unidades base há em uma unidade de exibição (caixa com 12 = 12).
    fator_conversao     INTEGER NOT NULL CHECK (fator_conversao > 0),
    custo_medio         INTEGER NOT NULL DEFAULT 0 CHECK (custo_medio >= 0),
    custo_ultima_compra INTEGER NOT NULL DEFAULT 0 CHECK (custo_ultima_compra >= 0),
    -- Mantido pelo gatilho de movimento_estoque; não alterar diretamente.
    estoque_atual       INTEGER NOT NULL DEFAULT 0,
    estoque_minimo      INTEGER NOT NULL DEFAULT 0 CHECK (estoque_minimo >= 0),
    fornecedor_id       INTEGER REFERENCES fornecedor(id),
    ativo               INTEGER NOT NULL DEFAULT 1 CHECK (ativo IN (0, 1)),
    CHECK (
        (unidade_exibicao = 'kg' AND unidade_base = 'g'  AND fator_conversao = 1000) OR
        (unidade_exibicao = 'g'  AND unidade_base = 'g'  AND fator_conversao = 1) OR
        (unidade_exibicao = 'L'  AND unidade_base = 'mL' AND fator_conversao = 1000) OR
        (unidade_exibicao = 'mL' AND unidade_base = 'mL' AND fator_conversao = 1) OR
        (unidade_exibicao = 'un' AND unidade_base = 'un' AND fator_conversao = 1) OR
        (unidade_exibicao = 'cx' AND unidade_base = 'un')
    )
) STRICT;
CREATE INDEX idx_insumo_nome ON insumo(nome COLLATE NOCASE);
CREATE INDEX idx_insumo_categoria ON insumo(categoria_id);
CREATE INDEX idx_insumo_fornecedor ON insumo(fornecedor_id);

CREATE TABLE compra (
    id              INTEGER PRIMARY KEY,
    data            TEXT NOT NULL CHECK (data IS date(data)),
    fornecedor_id   INTEGER REFERENCES fornecedor(id),
    total           INTEGER NOT NULL CHECK (total >= 0),
    forma_pagamento TEXT NOT NULL CHECK (forma_pagamento IN ('dinheiro', 'pix', 'debito', 'credito', 'boleto')),
    vencimento      TEXT NOT NULL CHECK (vencimento IS date(vencimento)),
    pago_em         TEXT CHECK (pago_em IS date(pago_em)),
    cancelada_em    TEXT CHECK (cancelada_em IS datetime(cancelada_em)),
    observacoes     TEXT NOT NULL DEFAULT ''
) STRICT;
CREATE INDEX idx_compra_pago_em ON compra(pago_em);
CREATE INDEX idx_compra_fornecedor ON compra(fornecedor_id);

CREATE TABLE compra_item (
    id          INTEGER PRIMARY KEY,
    compra_id   INTEGER NOT NULL REFERENCES compra(id) ON DELETE CASCADE,
    insumo_id   INTEGER NOT NULL REFERENCES insumo(id),
    quantidade  INTEGER NOT NULL CHECK (quantidade > 0),
    valor_total INTEGER NOT NULL CHECK (valor_total >= 0)
) STRICT;
CREATE INDEX idx_compra_item_compra ON compra_item(compra_id);
CREATE INDEX idx_compra_item_insumo ON compra_item(insumo_id);

-- --------------------------------------------------------------- Produtos
CREATE TABLE categoria_produto (
    id               INTEGER PRIMARY KEY,
    nome             TEXT NOT NULL UNIQUE COLLATE NOCASE CHECK (trim(nome) <> ''),
    tipo             TEXT NOT NULL CHECK (tipo IN ('pizza', 'esfiha', 'bebida', 'combo', 'outro')),
    -- Bebida alcoólica fica fora da redução de CBS/IBS de bares e restaurantes.
    bebida_alcoolica INTEGER NOT NULL DEFAULT 0 CHECK (bebida_alcoolica IN (0, 1))
) STRICT;

CREATE TABLE produto (
    id              INTEGER PRIMARY KEY,
    nome            TEXT NOT NULL CHECK (trim(nome) <> ''),
    categoria_id    INTEGER NOT NULL REFERENCES categoria_produto(id),
    tamanho         TEXT NOT NULL DEFAULT '',
    -- Margem sobre o preço de venda; 100% tornaria o preço infinito.
    margem_desejada INTEGER NOT NULL DEFAULT 6000 CHECK (margem_desejada BETWEEN 0 AND 9999),
    preco_venda     INTEGER NOT NULL DEFAULT 0 CHECK (preco_venda >= 0),
    preco_manual    INTEGER NOT NULL DEFAULT 0 CHECK (preco_manual IN (0, 1)),
    -- Custo que o usuário já viu; diferente do atual = "revise o preço".
    custo_revisado  INTEGER NOT NULL DEFAULT 0 CHECK (custo_revisado >= 0),
    ativo           INTEGER NOT NULL DEFAULT 1 CHECK (ativo IN (0, 1))
) STRICT;
CREATE INDEX idx_produto_nome ON produto(nome COLLATE NOCASE);
CREATE INDEX idx_produto_categoria ON produto(categoria_id);

CREATE TABLE ficha_item (
    id            INTEGER PRIMARY KEY,
    produto_id    INTEGER NOT NULL REFERENCES produto(id) ON DELETE CASCADE,
    insumo_id     INTEGER REFERENCES insumo(id),
    componente_id INTEGER REFERENCES produto(id),
    quantidade    INTEGER NOT NULL CHECK (quantidade > 0),
    CHECK ((insumo_id IS NULL) <> (componente_id IS NULL)),
    CHECK (componente_id IS NULL OR componente_id <> produto_id),
    UNIQUE (produto_id, insumo_id),
    UNIQUE (produto_id, componente_id)
) STRICT;
CREATE INDEX idx_ficha_insumo ON ficha_item(insumo_id);
CREATE INDEX idx_ficha_componente ON ficha_item(componente_id);

-- --------------------------------------------------------------- Clientes
CREATE TABLE cliente (
    id          INTEGER PRIMARY KEY,
    nome        TEXT NOT NULL CHECK (trim(nome) <> ''),
    telefone    TEXT NOT NULL DEFAULT '',
    endereco    TEXT NOT NULL DEFAULT '',
    bairro      TEXT NOT NULL DEFAULT '',
    aniversario TEXT CHECK (aniversario IS date(aniversario)),
    observacoes TEXT NOT NULL DEFAULT '',
    ativo       INTEGER NOT NULL DEFAULT 1 CHECK (ativo IN (0, 1))
) STRICT;
CREATE INDEX idx_cliente_nome ON cliente(nome COLLATE NOCASE);
CREATE INDEX idx_cliente_telefone ON cliente(telefone);

CREATE TABLE tag (
    id   INTEGER PRIMARY KEY,
    nome TEXT NOT NULL UNIQUE COLLATE NOCASE CHECK (trim(nome) <> '')
) STRICT;

CREATE TABLE cliente_tag (
    cliente_id INTEGER NOT NULL REFERENCES cliente(id) ON DELETE CASCADE,
    tag_id     INTEGER NOT NULL REFERENCES tag(id) ON DELETE CASCADE,
    PRIMARY KEY (cliente_id, tag_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX idx_cliente_tag_tag ON cliente_tag(tag_id);

-- ----------------------------------------------------------------- Vendas
CREATE TABLE venda (
    id                  INTEGER PRIMARY KEY,
    data_hora           TEXT NOT NULL CHECK (data_hora IS datetime(data_hora)),
    canal               TEXT NOT NULL DEFAULT 'balcao' CHECK (canal IN ('balcao', 'salao', 'delivery')),
    cliente_id          INTEGER REFERENCES cliente(id),
    forma_pagamento     TEXT NOT NULL CHECK (forma_pagamento IN ('dinheiro', 'pix', 'debito', 'credito', 'fiado')),
    desconto            INTEGER NOT NULL DEFAULT 0 CHECK (desconto >= 0),
    taxa_entrega        INTEGER NOT NULL DEFAULT 0 CHECK (taxa_entrega >= 0),
    total               INTEGER NOT NULL CHECK (total >= 0),
    status              TEXT NOT NULL DEFAULT 'concluida' CHECK (status IN ('concluida', 'cancelada')),
    cancelada_em        TEXT CHECK (cancelada_em IS datetime(cancelada_em)),
    motivo_cancelamento TEXT NOT NULL DEFAULT '',
    CHECK (forma_pagamento <> 'fiado' OR cliente_id IS NOT NULL),
    CHECK ((status = 'cancelada') = (cancelada_em IS NOT NULL))
) STRICT;
CREATE INDEX idx_venda_data ON venda(data_hora);
CREATE INDEX idx_venda_cliente ON venda(cliente_id);

CREATE TABLE venda_item (
    id             INTEGER PRIMARY KEY,
    venda_id       INTEGER NOT NULL REFERENCES venda(id) ON DELETE CASCADE,
    produto_id     INTEGER NOT NULL REFERENCES produto(id),
    -- Nome, preço e custo congelados no momento da venda.
    descricao      TEXT NOT NULL,
    quantidade     INTEGER NOT NULL CHECK (quantidade > 0),
    preco_unitario INTEGER NOT NULL CHECK (preco_unitario >= 0),
    custo_unitario INTEGER NOT NULL CHECK (custo_unitario >= 0)
) STRICT;
CREATE INDEX idx_venda_item_venda ON venda_item(venda_id);
CREATE INDEX idx_venda_item_produto ON venda_item(produto_id);

-- Só é preenchida em pizzas com mais de um sabor.
CREATE TABLE venda_item_sabor (
    id            INTEGER PRIMARY KEY,
    venda_item_id INTEGER NOT NULL REFERENCES venda_item(id) ON DELETE CASCADE,
    produto_id    INTEGER NOT NULL REFERENCES produto(id),
    fracao        INTEGER NOT NULL CHECK (fracao BETWEEN 1 AND 9999), -- centésimos de %
    UNIQUE (venda_item_id, produto_id)
) STRICT;
CREATE INDEX idx_venda_item_sabor_produto ON venda_item_sabor(produto_id);

CREATE TABLE recebimento_fiado (
    id              INTEGER PRIMARY KEY,
    venda_id        INTEGER NOT NULL REFERENCES venda(id),
    data            TEXT NOT NULL CHECK (data IS date(data)),
    valor           INTEGER NOT NULL CHECK (valor > 0),
    forma_pagamento TEXT NOT NULL CHECK (forma_pagamento IN ('dinheiro', 'pix', 'debito', 'credito'))
) STRICT;
CREATE INDEX idx_recebimento_venda ON recebimento_fiado(venda_id);
CREATE INDEX idx_recebimento_data ON recebimento_fiado(data);

-- ---------------------------------------------------------------- Estoque
CREATE TABLE movimento_estoque (
    id             INTEGER PRIMARY KEY,
    insumo_id      INTEGER NOT NULL REFERENCES insumo(id),
    data_hora      TEXT NOT NULL CHECK (data_hora IS datetime(data_hora)),
    tipo           TEXT NOT NULL CHECK (tipo IN ('entrada', 'saida', 'ajuste', 'perda', 'estorno')),
    quantidade     INTEGER NOT NULL, -- positiva entra, negativa sai
    custo_unitario INTEGER NOT NULL DEFAULT 0 CHECK (custo_unitario >= 0),
    venda_id       INTEGER REFERENCES venda(id),
    compra_id      INTEGER REFERENCES compra(id),
    motivo         TEXT NOT NULL DEFAULT '',
    CHECK (
        (tipo = 'entrada' AND quantidade > 0) OR
        (tipo IN ('saida', 'perda') AND quantidade < 0) OR
        (tipo IN ('ajuste', 'estorno') AND quantidade <> 0)
    ),
    CHECK (venda_id IS NULL OR compra_id IS NULL)
) STRICT;
CREATE INDEX idx_movimento_insumo_data ON movimento_estoque(insumo_id, data_hora);
CREATE INDEX idx_movimento_venda ON movimento_estoque(venda_id);
CREATE INDEX idx_movimento_compra ON movimento_estoque(compra_id);

CREATE TRIGGER trg_movimento_atualiza_estoque
AFTER INSERT ON movimento_estoque
BEGIN
    UPDATE insumo SET estoque_atual = estoque_atual + NEW.quantidade WHERE id = NEW.insumo_id;
END;

-- O extrato é um livro: corrige-se com um novo lançamento, nunca apagando.
CREATE TRIGGER trg_movimento_sem_alteracao
BEFORE UPDATE ON movimento_estoque
BEGIN
    SELECT RAISE(ABORT, 'movimento de estoque não pode ser alterado; lance um ajuste');
END;

CREATE TRIGGER trg_movimento_sem_exclusao
BEFORE DELETE ON movimento_estoque
BEGIN
    SELECT RAISE(ABORT, 'movimento de estoque não pode ser excluído; lance um ajuste');
END;

-- ----------------------------------------------------------- Funcionários
CREATE TABLE funcionario (
    id            INTEGER PRIMARY KEY,
    nome          TEXT NOT NULL CHECK (trim(nome) <> ''),
    funcao        TEXT NOT NULL DEFAULT '',
    salario_base  INTEGER NOT NULL DEFAULT 0 CHECK (salario_base >= 0),
    data_admissao TEXT CHECK (data_admissao IS date(data_admissao)),
    vinculo       TEXT NOT NULL CHECK (vinculo IN ('clt', 'diarista', 'freelancer')),
    ativo         INTEGER NOT NULL DEFAULT 1 CHECK (ativo IN (0, 1))
) STRICT;

CREATE TABLE pagamento_funcionario (
    id             INTEGER PRIMARY KEY,
    funcionario_id INTEGER NOT NULL REFERENCES funcionario(id),
    competencia    TEXT NOT NULL CHECK (competencia || '-01' IS date(competencia || '-01')), -- AAAA-MM
    data           TEXT NOT NULL CHECK (data IS date(data)),
    valor          INTEGER NOT NULL CHECK (valor > 0),
    fgts           INTEGER NOT NULL DEFAULT 0 CHECK (fgts >= 0),
    inss_patronal  INTEGER NOT NULL DEFAULT 0 CHECK (inss_patronal >= 0),
    -- Reserva: informativa, não sai do caixa até o 13º ser pago.
    provisao_13    INTEGER NOT NULL DEFAULT 0 CHECK (provisao_13 >= 0)
) STRICT;
CREATE INDEX idx_pagamento_funcionario ON pagamento_funcionario(funcionario_id);
CREATE INDEX idx_pagamento_data ON pagamento_funcionario(data);

-- ---------------------------------------------------- Despesas e receitas
CREATE TABLE categoria_despesa (
    id   INTEGER PRIMARY KEY,
    nome TEXT NOT NULL UNIQUE COLLATE NOCASE CHECK (trim(nome) <> '')
) STRICT;

CREATE TABLE despesa_recorrente (
    id                 INTEGER PRIMARY KEY,
    categoria_id       INTEGER NOT NULL REFERENCES categoria_despesa(id),
    descricao          TEXT NOT NULL CHECK (trim(descricao) <> ''),
    valor              INTEGER NOT NULL CHECK (valor > 0),
    frequencia         TEXT NOT NULL CHECK (frequencia IN ('semanal', 'mensal')),
    proximo_vencimento TEXT NOT NULL CHECK (proximo_vencimento IS date(proximo_vencimento)),
    ativo              INTEGER NOT NULL DEFAULT 1 CHECK (ativo IN (0, 1))
) STRICT;
CREATE INDEX idx_recorrente_categoria ON despesa_recorrente(categoria_id);

CREATE TABLE despesa (
    id            INTEGER PRIMARY KEY,
    categoria_id  INTEGER NOT NULL REFERENCES categoria_despesa(id),
    recorrente_id INTEGER REFERENCES despesa_recorrente(id) ON DELETE SET NULL,
    descricao     TEXT NOT NULL CHECK (trim(descricao) <> ''),
    valor         INTEGER NOT NULL CHECK (valor > 0),
    vencimento    TEXT NOT NULL CHECK (vencimento IS date(vencimento)),
    pago_em       TEXT CHECK (pago_em IS date(pago_em)),
    observacoes   TEXT NOT NULL DEFAULT '',
    UNIQUE (recorrente_id, vencimento)
) STRICT;
CREATE INDEX idx_despesa_pago_em ON despesa(pago_em);
CREATE INDEX idx_despesa_vencimento ON despesa(vencimento);
CREATE INDEX idx_despesa_categoria ON despesa(categoria_id);

CREATE TABLE categoria_receita (
    id   INTEGER PRIMARY KEY,
    nome TEXT NOT NULL UNIQUE COLLATE NOCASE CHECK (trim(nome) <> '')
) STRICT;

CREATE TABLE receita_manual (
    id           INTEGER PRIMARY KEY,
    categoria_id INTEGER NOT NULL REFERENCES categoria_receita(id),
    data         TEXT NOT NULL CHECK (data IS date(data)),
    descricao    TEXT NOT NULL CHECK (trim(descricao) <> ''),
    valor        INTEGER NOT NULL CHECK (valor > 0),
    observacoes  TEXT NOT NULL DEFAULT ''
) STRICT;
CREATE INDEX idx_receita_data ON receita_manual(data);
CREATE INDEX idx_receita_categoria ON receita_manual(categoria_id);

-- --------------------------------------------------------------- Impostos
CREATE TABLE tributo_config (
    id              INTEGER PRIMARY KEY,
    regime          TEXT NOT NULL CHECK (regime IN ('mei', 'simples_nacional', 'lucro_presumido')),
    codigo          TEXT NOT NULL CHECK (codigo IN
                        ('DAS', 'ISS', 'ICMS', 'PIS', 'COFINS', 'CBS', 'IBS', 'IRPJ', 'CSLL')),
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

-- --------------------------------------------------------------- Sistema
CREATE TABLE configuracao (
    chave TEXT PRIMARY KEY,
    valor TEXT NOT NULL
) STRICT, WITHOUT ROWID;

CREATE TABLE log_evento (
    id          INTEGER PRIMARY KEY,
    data_hora   TEXT NOT NULL CHECK (data_hora IS datetime(data_hora)),
    acao        TEXT NOT NULL,
    entidade    TEXT NOT NULL,
    entidade_id INTEGER,
    detalhe     TEXT NOT NULL DEFAULT ''
) STRICT;
CREATE INDEX idx_log_data ON log_evento(data_hora);

-- -------------------------------------------------------- Fluxo de caixa
-- Fonte única do que entrou e saiu do caixa. "valor" é sempre positivo.
CREATE VIEW v_fluxo_caixa (data, tipo, origem, origem_id, categoria, descricao, valor) AS
SELECT date(data_hora), 'entrada', 'venda', id, 'Vendas', 'Venda nº ' || id, total
  FROM venda
 WHERE status = 'concluida' AND forma_pagamento <> 'fiado'
UNION ALL
SELECT r.data, 'entrada', 'recebimento_fiado', r.id, 'Vendas', 'Fiado da venda nº ' || r.venda_id, r.valor
  FROM recebimento_fiado r
  JOIN venda v ON v.id = r.venda_id
 WHERE v.status = 'concluida'
UNION ALL
SELECT r.data, 'entrada', 'receita_manual', r.id, c.nome, r.descricao, r.valor
  FROM receita_manual r
  JOIN categoria_receita c ON c.id = r.categoria_id
UNION ALL
SELECT pago_em, 'saida', 'compra', id, 'Insumos', 'Compra nº ' || id, total
  FROM compra
 WHERE pago_em IS NOT NULL AND cancelada_em IS NULL
UNION ALL
SELECT d.pago_em, 'saida', 'despesa', d.id, c.nome, d.descricao, d.valor
  FROM despesa d
  JOIN categoria_despesa c ON c.id = d.categoria_id
 WHERE d.pago_em IS NOT NULL
UNION ALL
SELECT p.data, 'saida', 'folha', p.id, 'Folha', f.nome, p.valor + p.fgts + p.inss_patronal
  FROM pagamento_funcionario p
  JOIN funcionario f ON f.id = p.funcionario_id;
