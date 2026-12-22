# Banco de dados

A definição completa está em [`migrations/001_inicial.sql`](../migrations/001_inicial.sql)
e os dados iniciais em [`migrations/002_dados_iniciais.sql`](../migrations/002_dados_iniciais.sql).
A [`003_cadastros.sql`](../migrations/003_cadastros.sql) acrescenta o dia das despesas mensais e os encargos CLT, a
[`004_percentual_unico.sql`](../migrations/004_percentual_unico.sql) traz o percentual único de impostos e a
[`005_fidelidade_e_receitas.sql`](../migrations/005_fidelidade_e_receitas.sql), os clientes fiéis, os brindes e as
receitas com quantidade a informar.

Uma migração já distribuída nunca é editada: mudanças entram em um arquivo novo,
registrado em `src/infrastructure/migracoes.rs`.

## Convenções

| Dado | Como é gravado | Exemplo |
|---|---|---|
| Dinheiro | centavos | R$ 12,50 → `1250` |
| Quantidade | milésimos da unidade base (g, mL, un) | 1,5 kg → `1500000` |
| Custo unitário | milionésimos de real por unidade base | R$ 4,50/kg → `4500` |
| Percentual | centésimos de % | 18,5% → `1850` |
| Data | `AAAA-MM-DD` | `2026-12-22` |
| Data e hora | `AAAA-MM-DD HH:MM:SS`, hora local | `2026-12-22 20:15:00` |

Cadastros com histórico são desativados (`ativo = 0`), não apagados.

## Relacionamentos

```mermaid
erDiagram
    categoria_insumo ||--o{ insumo : classifica
    fornecedor |o--o{ insumo : fornece
    fornecedor |o--o{ compra : vende
    compra ||--o{ compra_item : contem
    insumo ||--o{ compra_item : comprado
    insumo ||--o{ movimento_estoque : movimenta
    compra |o--o{ movimento_estoque : origina
    venda |o--o{ movimento_estoque : origina
    categoria_produto ||--o{ produto : classifica
    produto ||--o{ ficha_item : "tem ficha"
    insumo |o--o{ ficha_item : compoe
    produto |o--o{ ficha_item : "compõe combo"
    cliente |o--o{ venda : compra
    cliente ||--o{ cliente_tag : tem
    tag ||--o{ cliente_tag : marca
    venda ||--o{ venda_item : contem
    produto ||--o{ venda_item : vendido
    venda_item ||--o{ venda_item_sabor : divide
    produto ||--o{ venda_item_sabor : sabor
    venda ||--o{ recebimento_fiado : quita
    funcionario ||--o{ pagamento_funcionario : recebe
    categoria_despesa ||--o{ despesa : classifica
    categoria_despesa ||--o{ despesa_recorrente : classifica
    despesa_recorrente |o--o{ despesa : gera
    categoria_receita ||--o{ receita_manual : classifica
```

`tributo_config`, `configuracao` e `log_evento` são independentes.

## Regras garantidas pelo banco

- `insumo.estoque_atual` é atualizado por gatilho a cada `movimento_estoque`.
- Movimentos de estoque não podem ser alterados nem excluídos; corrige-se com outro lançamento.
- Um item de ficha é um insumo **ou** um produto, nunca ambos.
- `ficha_item.quantidade` zero significa "a informar"; a receita fica sem custo até ser completada.
- `venda_item.brinde`: item dado de presente, com preço zero e baixa normal no estoque.
- Venda fiada exige cliente.
- Datas inexistentes, como 30/02, são recusadas.

Ciclos entre combos (A contém B, que contém A) são recusados pela aplicação ao salvar o
produto, pois o SQLite não permite essa consulta em gatilhos.

## Fluxo de caixa

A visão `v_fluxo_caixa` reúne tudo o que entrou e saiu, sem copiar valores:

- Entram: vendas concluídas (exceto fiado), fiado recebido e receitas manuais.
- Saem: compras e despesas **pagas**, salários, FGTS e INSS patronal.
- Ficam de fora: vendas e compras canceladas, contas a pagar e a provisão do 13º.

## Impostos

Cada linha de `tributo_config` vale para um regime e um período. Assim, em 2027 PIS e
COFINS dão lugar a CBS e IBS sem alterar os meses anteriores.

- `aliquota` vazia (NULL) significa "a informar" e nunca é tratada como zero.
- `base_percentual`: parte do faturamento tributada (IRPJ: 8%; CSLL: 12%).
- `reducao`: desconto sobre a alíquota (CBS e IBS de bares e restaurantes: 40%).
- `confirmado`: 0 até o usuário validar com o contador.

| Regime | Valores iniciais |
|---|---|
| Percentual único (padrão) | Um só % sobre o faturamento, começando em 4%, a confirmar |
| MEI | DAS calculado pelas regras do ano (`src/domain/mei.rs`), salvo se o usuário fixar um valor |
| Simples Nacional | DAS 4,00%, 1ª faixa do Anexo I |
| Lucro Presumido | PIS 0,65% e COFINS 3,00% até 31/12/2026; IRPJ 15% e CSLL 9%; ISS, ICMS, CBS e IBS a informar |
