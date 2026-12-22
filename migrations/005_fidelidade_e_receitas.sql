-- Quantidade zero = "a informar": a receita já diz o que vai no produto, mas não quanto.
-- O SQLite não altera um CHECK existente, por isso a tabela é recriada.
CREATE TABLE ficha_item_nova (
    id            INTEGER PRIMARY KEY,
    produto_id    INTEGER NOT NULL REFERENCES produto(id) ON DELETE CASCADE,
    insumo_id     INTEGER REFERENCES insumo(id),
    componente_id INTEGER REFERENCES produto(id),
    quantidade    INTEGER NOT NULL CHECK (quantidade >= 0),
    CHECK ((insumo_id IS NULL) <> (componente_id IS NULL)),
    CHECK (componente_id IS NULL OR componente_id <> produto_id),
    UNIQUE (produto_id, insumo_id),
    UNIQUE (produto_id, componente_id)
) STRICT;
INSERT INTO ficha_item_nova (id, produto_id, insumo_id, componente_id, quantidade)
SELECT id, produto_id, insumo_id, componente_id, quantidade FROM ficha_item;
DROP TABLE ficha_item;
ALTER TABLE ficha_item_nova RENAME TO ficha_item;
CREATE INDEX idx_ficha_insumo ON ficha_item(insumo_id);
CREATE INDEX idx_ficha_componente ON ficha_item(componente_id);

-- 1 = o dono marcou como fiel, mesmo sem o número de pedidos da regra.
ALTER TABLE cliente ADD COLUMN fiel INTEGER NOT NULL DEFAULT 0 CHECK (fiel IN (0, 1));

-- Brinde sai do estoque, mas não é cobrado.
ALTER TABLE venda_item ADD COLUMN brinde INTEGER NOT NULL DEFAULT 0 CHECK (brinde IN (0, 1));
