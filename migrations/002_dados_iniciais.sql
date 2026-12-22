INSERT INTO categoria_insumo (nome) VALUES
    ('Massa'), ('Molho'), ('Queijo'), ('Recheio'), ('Embalagem'), ('Bebida'), ('Outros');

INSERT INTO categoria_produto (nome, tipo, bebida_alcoolica) VALUES
    ('Pizzas', 'pizza', 0),
    ('Esfihas', 'esfiha', 0),
    ('Bebidas', 'bebida', 0),
    ('Bebidas alcoólicas', 'bebida', 1),
    ('Combos', 'combo', 0),
    ('Outros', 'outro', 0);

INSERT INTO categoria_despesa (nome) VALUES
    ('Aluguel'), ('Energia'), ('Água'), ('Internet'), ('Gás'), ('Embalagens'),
    ('Manutenção'), ('Marketing'), ('Impostos'), ('Folha'), ('Outros');

INSERT INTO categoria_receita (nome) VALUES ('Eventos'), ('Encomendas'), ('Outros');

INSERT INTO tag (nome) VALUES ('VIP'), ('Recorrente'), ('Inativo');

INSERT INTO configuracao (chave, valor) VALUES
    ('nome_estabelecimento', 'Minha Pizzaria'),
    ('cnpj', ''),
    ('regime_tributario', 'simples_nacional'),
    ('tema', 'claro'),
    ('regra_meio_a_meio', 'maior_preco');

-- Pontos de partida, todos com confirmado = 0 até o usuário validar com o contador.
-- Alíquota NULL = a informar; nunca é tratada como zero.
INSERT INTO tributo_config
    (regime, codigo, aliquota, base_percentual, reducao, valor_fixo, vigencia_inicio, vigencia_fim) VALUES
    -- MEI paga valor fixo por mês, informado pelo usuário.
    ('mei',              'DAS',  NULL, 10000,    0, 0, '2000-01-01', NULL),
    -- 1ª faixa do Anexo I; o correto é a alíquota efetiva da empresa.
    ('simples_nacional', 'DAS',   400, 10000,    0, 0, '2018-01-01', NULL),
    ('lucro_presumido',  'ISS',  NULL, 10000,    0, 0, '2000-01-01', NULL),
    ('lucro_presumido',  'ICMS', NULL, 10000,    0, 0, '2000-01-01', NULL),
    ('lucro_presumido',  'PIS',    65, 10000,    0, 0, '2000-01-01', '2026-12-31'),
    ('lucro_presumido',  'COFINS', 300, 10000,   0, 0, '2000-01-01', '2026-12-31'),
    ('lucro_presumido',  'IRPJ', 1500,   800,    0, 0, '2000-01-01', NULL),
    ('lucro_presumido',  'CSLL',  900,  1200,    0, 0, '2000-01-01', NULL),
    ('lucro_presumido',  'CBS',  NULL, 10000, 4000, 0, '2027-01-01', NULL),
    ('lucro_presumido',  'IBS',  NULL, 10000, 4000, 0, '2027-01-01', NULL);
