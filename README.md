# Pizzaria Gestor

CRM e gestão financeira para pizzaria e esfiharia. Roda inteiramente no seu
computador, sem internet, e guarda tudo em um único arquivo.

Tem vendas, estoque, insumos, produtos com ficha técnica, clientes, funcionários, despesas,
receitas, finanças, impostos, relatórios, backup e um dashboard com gráficos.

## Instalar

Baixe o arquivo do seu sistema na página de [releases](https://github.com/jcantos89/Teste/releases).

**Windows 10 ou 11:** abra o arquivo `.msi` e siga as telas. Não pede senha de administrador e
cria atalhos no menu Iniciar e na área de trabalho. O instalador não é assinado digitalmente: se
o Windows mostrar "O Windows protegeu o computador", clique em **Mais informações** e em
**Executar assim mesmo**.

**Linux (64 bits, Ubuntu 22.04, Debian 12 ou mais novo):** permita a execução do `.AppImage` e abra-o:

```bash
chmod +x PizzariaGestor-*.AppImage
```

```bash
./PizzariaGestor-*.AppImage
```

**Atualizar:** instale a versão nova por cima, ou troque o arquivo `.AppImage`. Faça um backup
antes. **Desinstalar** não apaga seus dados.

## Compilar e executar

É preciso ter o [Rust](https://rustup.rs). A versão correta (1.100.1) é baixada
sozinha na primeira compilação, que precisa de internet. O programa pronto não precisa.

### Windows 10 ou 11

1. Instale o [Visual Studio Build Tools](https://visualstudio.microsoft.com/pt-br/visual-cpp-build-tools/)
   e marque **Desenvolvimento para desktop com C++**.
2. Instale o Rust pelo `rustup-init.exe`, aceitando as opções padrão.
3. Na pasta do projeto, pelo PowerShell:

```powershell
cargo run --release
```

O programa fica em `target\release\pizzaria-gestor.exe`. Pode ser copiado para
outro computador com Windows sem instalar mais nada. Como não é assinado
digitalmente, o SmartScreen pode avisar na primeira abertura.

Se aparecer "Não foi possível abrir a janela do programa", atualize o driver de vídeo.
Se não resolver, tente outro modo gráfico (`gl` ou `vulkan`):

```powershell
$env:WGPU_BACKEND = "gl"; .\target\release\pizzaria-gestor.exe
```

### Linux (Debian/Ubuntu)

```bash
sudo apt install build-essential zenity
```

```bash
cargo run --release
```

### macOS

```bash
xcode-select --install
```

```bash
cargo run --release
```

### Instaladores

O GitHub Actions monta e testa o `.msi` e o `.AppImage` (pasta `instaladores`). Para lançar uma
versão, mude `version` no `Cargo.toml`, atualize `instaladores/notas.md` e envie um tag como
`v0.3.0`. O release é criado como rascunho, para ser conferido e publicado na página do GitHub.

### Testes

```bash
cargo test
```

## Como usar

Ao abrir, escolha o modo:

- **Gestão total**: todas as telas, com o menu.
- **Ponto de venda**: só as vendas, em tela cheia. "Sair do ponto de venda" volta ao início sem
  perder o pedido em andamento.

Na gestão, "Trocar de modo", no fim do menu, volta a essa escolha.

1. **Insumos**: cadastre cada matéria-prima com o custo e o estoque de hoje. Depois, registre
   as compras: elas aumentam o estoque e recalculam o custo médio.
2. **Produtos**: monte a ficha técnica (quantidades em g, mL ou unidades). Um combo é um
   produto cuja ficha contém outros produtos. Falta um ingrediente? "Cadastrar ingrediente" abre
   por cima, e o novo insumo já entra na ficha. Quantidade em branco fica "A completar": sem ela
   não há custo, preço sugerido nem baixa no estoque.
3. Quando o custo de um produto varia 1% ou mais, ele aparece para revisão. O preço de venda
   **nunca muda sozinho**: você escolhe entre o sugerido e o atual.
4. **Despesas**: escolha "Mensal" ou "Semanal" para que ela seja lançada sozinha a cada vencimento.
5. **Vendas**: clique nos produtos, escolha canal e pagamento e finalize. A quantidade pode ser
   digitada: clique no número e escreva, por exemplo, 100. Para meio a meio,
   use "Dividir com outro sabor" no item (até 4 sabores do mesmo tamanho). Em Configurações você
   define se cobra o sabor mais caro ou a média.
6. **Estoque**: cada venda baixa os ingredientes pela ficha técnica. Lance perdas e, de tempos
   em tempos, faça a contagem: o sistema acerta a diferença.

A venda **não é bloqueada** por falta de estoque; o saldo fica negativo e aparece como "Conferir".
Cancelar uma venda devolve ao estoque exatamente o que ela tirou. Vendas no fiado só entram no
caixa quando o cliente paga, na aba "Fiado".

A margem é calculada **sobre o preço de venda**: custo de R$ 20 com margem de 60% sugere R$ 50.

O mesmo botão de cadastrar sem sair da janela existe para categorias, fornecedores, insumos (na
compra e no estoque), clientes (na venda) e tags.

### Comanda da cozinha

Ao finalizar uma venda, a comanda sai na impressora térmica de cupom (papel de 80 ou 58 mm): número
do pedido, cliente, itens numerados com a quantidade, cada sabor em uma linha e o que vai em cada
combo. Na entrega, termina com o endereço em letra grande, para colar na caixa.

1. Instale a impressora no Windows (ou no CUPS, no Linux), com o programa do fabricante.
2. Na primeira venda, ou em **Configurações**, escolha a impressora e a largura do papel. "Imprimir
   teste" mostra se está tudo certo.

Se o papel acabar, imprima de novo em **Vendas realizadas**, no ícone da impressora. Para não
imprimir, desmarque "Imprimir a comanda ao finalizar cada venda". Vendas lançadas em outra data não
são impressas. O endereço vem do cadastro do cliente. Se sobrar papel em branco no fim, escolha o
papel de rolo (de comprimento variável) nas preferências da impressora no Windows.

### Clientes fiéis e brindes

Quem faz 5 pedidos em 90 dias ganha um selo, visível em **Clientes** e na hora da venda. Mude a
regra e o brinde sugerido em **Configurações**. Para dar o selo antes disso, marque "Marcar como
cliente fiel" no cadastro.

Quando está na hora de um presente, o selo vira "Brinde". Na venda, escolha o produto em "Dar um
brinde neste pedido": ele entra por R$ 0,00 e baixa o estoque. O próximo brinde é lembrado depois
de mais 5 pedidos.

### Cardápio dos panfletos

Em **Configurações**, "Carregar cardápio" cadastra as pizzas, esfihas e bebidas dos panfletos, com
os ingredientes de cada uma e sem preço, estoque ou quantidades. O que já existe não muda, e
repetir não duplica. Massa, molho e embalagem não estão nos panfletos: acrescente-os às fichas
para o custo ficar certo. Para vender já, defina só o preço ("Definir outro").

Para gerar um banco pronto, só com o cardápio:

```bash
cargo run --example cardapio -- pasta
```

| Atalho | Ação |
|---|---|
| Ctrl+N | Novo cadastro na tela atual |
| Ctrl+F | Ir para a busca |
| Ctrl+S | Salvar o formulário ou finalizar a venda |
| Enter na busca de produtos | Adicionar o primeiro da lista ao pedido |
| Esc | Fechar o formulário |

Cadastros com histórico não são apagados, apenas desativados. Marque "Mostrar inativos" para reativá-los.

### Como o dashboard calcula

- **Faturamento** é o que foi vendido no mês, pago ou não. **Lucro líquido** é o dinheiro que
  entrou menos o que saiu, e a **margem** é esse lucro dividido pelo que entrou.
- **Impostos estimados** ficam à parte: só reduzem o lucro quando você paga a guia.
- **Venda média por dia da semana** não inclui o dia de hoje, que ainda não acabou. Dias sem
  venda, desde a primeira venda registrada, entram na conta.
- **Dias mais lucrativos** considera vendas menos ingredientes, nos últimos 12 meses.
- **Vendas por categoria** soma os itens antes de desconto e taxa de entrega.
- As frases automáticas olham os últimos 90 dias. As que falam do dia mais forte e do horário de
  pico só aparecem depois de duas semanas de vendas.

## Onde ficam os dados

| Sistema | Pasta |
|---|---|
| Windows | `%LOCALAPPDATA%\PizzariaGestor` |
| Linux | `~/.local/share/PizzariaGestor` (configuração em `~/.config/PizzariaGestor`) |
| macOS | `~/Library/Application Support/PizzariaGestor` |

- `pizzaria.db`: todos os seus dados. A tela Configurações mostra o caminho completo.
- `backups`: os backups automáticos.
- `erros.log`: criado somente se o programa falhar.
- `config.toml`: opcional; crie-o para guardar o banco em outro lugar.

```toml
# No Windows, use aspas simples por causa das barras invertidas.
caminho_banco = 'D:\Loja\pizzaria.db'
```

A variável de ambiente `PIZZARIA_DIR` coloca configuração e dados em uma pasta só.

Evite pastas de rede ou sincronizadas (OneDrive, Google Drive): podem corromper o banco.

## Backup e restauração

Tudo fica em **Configurações**, no quadro **Backup**.

**Automático.** Já vem ligado. O programa faz um backup por dia, ao abrir, e o atualiza ao
fechar. Ficam guardados os 7 últimos, na pasta `backups`, ao lado dos dados. Se essa pasta não
estiver disponível, um aviso aparece e o programa continua funcionando.

**Manual.** Clique em "Fazer backup agora" e escolha a pasta, por exemplo a de um pendrive. O
arquivo recebe a data e a hora no nome e nunca substitui outro.

> Os backups automáticos ficam no mesmo computador. Se ele quebrar ou for roubado, vão junto.
> Use "Mudar a pasta" para gravá-los em outro disco ou faça um backup manual por semana em um
> pendrive guardado fora da loja.

**Restaurar.** Clique em "Restaurar um backup", escolha o arquivo `.db` e confirme. O arquivo é
conferido antes; se estiver danificado ou não for do programa, nada muda. Os dados que estavam
em uso são guardados em `backups`, com o nome `pizzaria-antes-de-restaurar-...`, e podem ser
restaurados do mesmo jeito. Esses arquivos não são apagados sozinhos.

**Se o programa não abrir** porque o banco está danificado: renomeie `pizzaria.db` (não o
apague), abra o programa, que começará vazio, e restaure o último backup.

## Levar os dados para outro computador

Tudo fica em um único banco de dados. Para levá-lo:

1. No computador atual, clique em "Exportar dados", na tela de início ou em Configurações, e
   salve o arquivo em um pendrive.
2. No outro, com a mesma versão do programa ou uma mais nova, clique em "Importar dados" e escolha
   o arquivo. O programa compara o que há nele com o que há no computador antes de confirmar.

A impressora da cozinha e a pasta de backups são escolhidas em cada computador.

Importar **troca** os dados, não soma: vendas feitas em dois computadores não se juntam. Use um de
cada vez. Os dados substituídos ficam guardados na pasta `backups`.

## Conhecer com dados fictícios

Abre uma pizzaria inventada, com 60 dias de vendas, compras e despesas:

```bash
cargo run --release -- --demo
```

No Windows, com o programa já compilado:

```powershell
.\target\release\pizzaria-gestor.exe --demo
```

Os dados fictícios ficam na pasta `demonstracao`, separados dos seus, e o menu mostra "Dados
fictícios". Para recomeçar, feche o programa e apague essa pasta.

## Impostos e CBS

Na tela **Impostos**, aba **Alíquotas**, digite o percentual do faturamento que vai para impostos
e clique em "Salvar percentual". O programa o aplica a tudo o que foi vendido no mês. O campo
começa com 4%, só como ponto de partida: troque pelo número do seu contador.

Quando o percentual mudar, marque "Mudar só a partir deste mês": os meses anteriores continuam
com o antigo. Sem marcar, a correção vale para todo o período em que ele estava em vigor.

### Cálculo detalhado (opcional)

Quem prefere separar cada tributo pode trocar "Percentual único" por MEI, Simples Nacional ou
Lucro Presumido e editar cada linha. No Simples, o programa calcula a alíquota efetiva do Anexo I
a partir do faturamento dos últimos 12 meses.

#### MEI

O programa calcula a guia mensal (DAS-MEI) e acompanha o limite de faturamento do ano:

| | 2026 | 2027 | 2028 |
|---|---|---|---|
| INSS | 5% do salário mínimo | 5% do salário mínimo | 5% do salário mínimo |
| ICMS (comércio) / ISS (serviços) | R$ 1,00 / R$ 5,00 | R$ 1,00 / R$ 5,00 | R$ 1,00 / R$ 5,00 |
| CBS e IBS | não há | R$ 1,00 | R$ 1,00 |
| Limite no ano | R$ 81.000 | R$ 110.000 | R$ 140.000 |
| Empregados | 1 | 2 | 2 |

De 2029 a 2033 o ICMS e o ISS diminuem e o IBS aumenta; esses valores já estão no programa. As
fontes são a Lei Complementar 214/2025 (CBS e IBS) e a 238/2026 (limite e empregados).

- Escolha a atividade do CNPJ e confira o **salário mínimo** todo janeiro. O de 2027 (R$ 1.743)
  é o valor anunciado; confirme quando o decreto sair.
- No ano de abertura do CNPJ, o limite é proporcional aos meses. Informe a data de abertura.
- Em "Vendido fora daqui", some o que foi faturado no ano sem passar pelo programa.
- "Usar outro valor de guia" troca o cálculo pelo seu número.

O programa não emite nota fiscal nem declara o DASN-SIMEI. Confirme com o contador se a atividade
(CNAE) do seu CNPJ é permitida ao MEI.

A **CBS** e o **IBS** têm alíquota, base de cálculo e redução próprias e, no Lucro Presumido,
substituem PIS e COFINS a partir de 01/01/2027. A alíquota começa vazia, como "A informar", e
o total avisa que está incompleto até você preenchê-la.

Quando uma alíquota mudar, edite o tributo e informe o mês em "Vale a partir de". Os meses
anteriores continuam com a antiga. Já a troca da **forma de calcular** vale para todos os meses mostrados.

A estimativa usa tudo o que foi vendido no mês, inclusive no fiado. Ela **não reduz o resultado**:
isso só acontece quando você lança o imposto pago em Despesas. Ficam fora da conta o adicional
de IRPJ, a substituição tributária e os créditos de CBS e IBS. O programa não substitui o contador.

## Relatórios

- **PDF do mês**: resultado, vendas, categorias e impostos estimados.
- **CSV** de vendas, despesas, insumos e clientes, no formato do Excel em português (separado por
  ponto e vírgula e com acentos).

## Arquitetura

```text
ui  →  application  →  infrastructure  →  domain
telas   casos de uso    SQLite             modelos e cálculos
```

A interface só chama `application`; os cálculos ficam em `domain`, sem banco nem tela.

| Escolha | Motivo |
|---|---|
| `egui`/`eframe` | Um executável só, sem navegador embutido, com gráficos na mesma janela |
| `wgpu` | Usa o DirectX no Windows, sem depender de driver OpenGL |
| SQLite embutido | Sem servidor e sem instalar nada |
| Inteiros para dinheiro e quantidade | Sem erros de arredondamento de ponto flutuante |
| Ícones embutidos | Mesma aparência em qualquer computador |
| `rusqlite` 0.43 | A 0.44 ainda não é aceita pela `rusqlite_migration` |
