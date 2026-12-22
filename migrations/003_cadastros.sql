-- Dia original do vencimento: sem ele, "todo dia 31" viraria dia 28 depois de fevereiro.
ALTER TABLE despesa_recorrente ADD COLUMN dia_mes INTEGER NOT NULL DEFAULT 1 CHECK (dia_mes BETWEEN 1 AND 31);

-- Percentuais sugeridos ao pagar um funcionário CLT (centésimos de %).
-- INSS patronal em zero: no Simples Nacional (Anexo I) ele já está no DAS.
INSERT INTO configuracao (chave, valor) VALUES
    ('encargo_fgts', '800'),
    ('encargo_inss_patronal', '0'),
    ('encargo_provisao_13', '833');
