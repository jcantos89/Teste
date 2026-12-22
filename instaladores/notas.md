Versão 0.1.1 do Pizzaria Gestor.

## O que mudou

- **Quantidade digitada na venda:** clique no número e escreva 100, sem apertar o + cem vezes.
- **Clientes fiéis:** selo no cadastro e na venda, com lembrete de brinde. O brinde sai do estoque e não é cobrado.
- **Cadastro sem sair da janela:** ingrediente e categoria no produto; insumo e fornecedor na compra; insumo no estoque; tag no cliente.
- **Cardápio dos panfletos:** Configurações > Carregar cardápio cadastra produtos e ingredientes, sem preço nem estoque.
- **MEI de 2027 em diante:** guia mensal calculada com CBS e IBS, novo limite de faturamento e aviso quando ele se aproxima.

## Qual arquivo baixar

| Sistema | Arquivo |
|---|---|
| Windows 10 ou 11 | o que termina em `.msi` |
| Linux 64 bits (Ubuntu 22.04, Debian 12 ou mais novo) | o que termina em `.AppImage` |

**Windows:** abra o arquivo e siga as telas. Não pede senha de administrador. O instalador não é assinado digitalmente: se aparecer "O Windows protegeu o computador", clique em **Mais informações** e em **Executar assim mesmo**.

**Linux:** nas propriedades do arquivo, permita a execução e abra-o. Pelo terminal: `chmod +x PizzariaGestor-*.AppImage`.

## Antes de atualizar

- Faça um backup em Configurações. Depois, instale por cima: seus dados continuam no mesmo lugar.
- Um banco aberto nesta versão não abre mais na 0.1.0.
- Quem usa MEI em Impostos deve conferir a atividade e o salário mínimo em **Alíquotas**.

`SHA256SUMS.txt` serve para conferir se o download está íntegro.
