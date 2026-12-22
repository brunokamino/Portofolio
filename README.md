# Astra Language

[Baixar Astra](#baixar-astra) · [Versões](#últimas-cinco-versões) · [Desempenho](#desempenho-da-astra-cpython-e-rust) · [Documentação](#documentação-da-astra) · [Código-fonte](Astra-Lang/)

> [!WARNING]
> **Astra 0.12.0-dev · PR #31 ainda em testes.** Para testar a nova máquina virtual, use uma pasta separada e mantenha sua instalação atual. A prévia do PR #25 usa o mesmo número de versão.

## Por que usar Astra?

**Programe como Python, mas do jeito Astra.**

Todo mês, você confere os pagamentos de uma planilha. Quando um colega precisa repetir a tarefa, como compartilhar a automação? Na Astra, você pode começar com um script que lê um CSV, acrescentar uma tela de consulta e entregar uma pasta com o programa e a máquina virtual.

Se você já usa Python, vai reconhecer a indentação, as listas e o `for`. Veja como a Astra expressa uma regra comum em relatórios.

### Zero é diferente de um campo vazio

Imagine três pagamentos. O primeiro vale R$ 150, o segundo veio em branco e o terceiro vale R$ 0. A regra é usar R$ 100 só onde falta o valor. Substituir o zero por engano acrescentaria R$ 100 ao relatório.

**Em Python**

```python
import math

pagamentos = [150, None, 0]
total = math.fsum(100 if valor is None else valor for valor in pagamentos)
print(total)
```

**Em Astra** · [Ver o exemplo incluído nos ZIPs](Astra-Lang/examples/total.astra)

```python
import math

pagamentos = [150, None, 0]
total = [valor ?? 100 for valor in pagamentos] |> math.fsum
print(total)
```

Os dois programas imprimem **`250.0`**. Na Astra, `??` trata apenas o valor ausente e preserva o zero. O operador `|>` passa a lista para `math.fsum`. Você lê a transformação na ordem em que ela acontece, do preenchimento à soma.

### O que muda no dia a dia?

| Tarefa | Em Python | Em Astra | Ganho prático |
| --- | --- | --- | --- |
| Conferir valores ausentes | A condição `valor is None` distingue o campo vazio de zero. | `valor ?? 100` aplica a mesma regra. | A regra de preenchimento fica curta e explícita. |
| Montar uma consulta de clientes | Com Tkinter, você combina a tabela, o campo de busca e os controles de página. | [`ui.choose`](Astra-Lang/examples/dialogos/relatorio.astra) reúne busca, paginação e seleção em uma chamada. | A função já devolve a linha escolhida, mesmo depois de filtrar a tabela. |
| Reaproveitar um formulário | Com Tkinter, você pode definir estilos e configurar os widgets individualmente. | [`ui.configure` e `ui.local`](Astra-Lang/examples/dialogos/agenda.astra) aplicam padrões e exceções por aba ou campo. | Você pode mudar a dica de um campo sem alterar o modelo usado nas outras telas. |
| Entregar o programa a um colega | Você pode preparar um ambiente Python ou usar um empacotador. | [`astra package dist`](Astra-Lang/docs/PROJETOS_UI.md#testes-e-distribuição) inclui a VM, o programa compilado e o iniciador. | O colega recebe uma pasta para o mesmo sistema e arquitetura, sem precisar instalar Python ou Rust. |

**Qual versão usar?** Para testar a nova VM, use os [ZIPs do PR #31](#baixar-astra). O exemplo de pagamentos também funciona nos [ZIPs do PR #25](#instaladores-do-pr-25). Para experimentar a AstraUI e os comandos de projeto do [PR #26](https://github.com/brunokamino/Portofolio/pull/26), siga o [guia de compilação e primeiros passos](Astra-Lang/docs/PROJETOS_UI.md#primeiros-passos). As janelas exigem Tcl/Tk 8.6 e `tclsh` no PATH. Cada tabela aceita até 2.000 linhas em memória.

[Aprenda a sintaxe](Astra-Lang/docs/GUIA_PT_BR.md) · [Crie sua primeira janela](Astra-Lang/docs/PROJETOS_UI.md#a-primeira-janela) · [Consulte o índice de funções](Astra-Lang/docs/INDICE_API.md) · [Como gerar o manual offline](Astra-Manual/)

## Baixar Astra

### Instaladores do PR #31 · Em testes

> [!WARNING]
> **Prévia experimental 0.12.0-dev sem assinatura.** Os ZIPs dos PRs #31 e #25 têm nomes iguais. Baixe e instale cada prévia em uma pasta diferente para preservar a instalação anterior.

A nova VM permite executar vários programas com `astra batch` e reutilizar processos entre tarefas. A opção `--stream` permite compilar o código por partes.

Escolha **Language** para desenvolver com o console, o manual e os exemplos, **Runtime** para executar scripts ou **Python** para integrar a Astra ao Python.

| Sistema | Language · completa | Runtime · essencial | Python · portátil |
| --- | --- | --- | --- |
| **Windows x64** | [Language ZIP](https://github.com/brunokamino/Portofolio/releases/download/astra-dev-50950800971/Astra-Language-0.12.0-dev-win32-x86_64.zip) | [Runtime ZIP](https://github.com/brunokamino/Portofolio/releases/download/astra-dev-50950800971/Astra-Runtime-0.12.0-dev-win32-x86_64.zip) | [Python ZIP](https://github.com/brunokamino/Portofolio/releases/download/astra-dev-50950800971/Astra-Python-0.12.0-dev-win32-x86_64.zip) |
| **Linux x64** | [Language ZIP](https://github.com/brunokamino/Portofolio/releases/download/astra-dev-50950800971/Astra-Language-0.12.0-dev-linux-x86_64.zip) | [Runtime ZIP](https://github.com/brunokamino/Portofolio/releases/download/astra-dev-50950800971/Astra-Runtime-0.12.0-dev-linux-x86_64.zip) | [Python ZIP](https://github.com/brunokamino/Portofolio/releases/download/astra-dev-50950800971/Astra-Python-0.12.0-dev-linux-x86_64.zip) |
| **macOS Apple Silicon** | [Language ZIP](https://github.com/brunokamino/Portofolio/releases/download/astra-dev-50950800971/Astra-Language-0.12.0-dev-darwin-arm64.zip) | [Runtime ZIP](https://github.com/brunokamino/Portofolio/releases/download/astra-dev-50950800971/Astra-Runtime-0.12.0-dev-darwin-arm64.zip) | [Python ZIP](https://github.com/brunokamino/Portofolio/releases/download/astra-dev-50950800971/Astra-Python-0.12.0-dev-darwin-arm64.zip) |

[Ver a prévia do PR #31](https://github.com/brunokamino/Portofolio/releases/tag/astra-dev-50950800971) · [SHA256SUMS do PR #31](https://github.com/brunokamino/Portofolio/releases/download/astra-dev-50950800971/SHA256SUMS) · [Baixar código-fonte do PR #31 (ZIP)](https://github.com/brunokamino/Portofolio/archive/09012226ba2ddbfd2876d7d213e39ad36d703d5f.zip) · [Gerar os pacotes localmente](Astra-Lang/docs/RELEASE.md)

### Instaladores do PR #25

**Astra 0.12.0-dev** · Prévia experimental do PR #25 com somas em lote para listas e métodos

Astra é uma linguagem para automação e análise de dados com sintaxe inspirada em Python. O compilador e a máquina virtual são escritos em Rust. Você pode executar arquivos `.astra` sem instalar o Python.

**[Baixar Astra Language do PR #25 para Windows x64 (.zip)](https://github.com/brunokamino/Portofolio/releases/download/astra-0.12.0-dev-batches/Astra-Language-0.12.0-dev-win32-x86_64.zip)**

Para começar, escolha **Language**. O pacote inclui o console, o manual, exemplos e os arquivos da extensão para VS Code.

| Sistema | Language · completa | Runtime · essencial | Python · portátil |
| --- | --- | --- | --- |
| **Windows x64** | [Language ZIP](https://github.com/brunokamino/Portofolio/releases/download/astra-0.12.0-dev-batches/Astra-Language-0.12.0-dev-win32-x86_64.zip) | [Runtime ZIP](https://github.com/brunokamino/Portofolio/releases/download/astra-0.12.0-dev-batches/Astra-Runtime-0.12.0-dev-win32-x86_64.zip) | [Python ZIP](https://github.com/brunokamino/Portofolio/releases/download/astra-0.12.0-dev-batches/Astra-Python-0.12.0-dev-win32-x86_64.zip) |
| **Linux x64** | [Language ZIP](https://github.com/brunokamino/Portofolio/releases/download/astra-0.12.0-dev-batches/Astra-Language-0.12.0-dev-linux-x86_64.zip) | [Runtime ZIP](https://github.com/brunokamino/Portofolio/releases/download/astra-0.12.0-dev-batches/Astra-Runtime-0.12.0-dev-linux-x86_64.zip) | [Python ZIP](https://github.com/brunokamino/Portofolio/releases/download/astra-0.12.0-dev-batches/Astra-Python-0.12.0-dev-linux-x86_64.zip) |
| **macOS Apple Silicon** | [Language ZIP](https://github.com/brunokamino/Portofolio/releases/download/astra-0.12.0-dev-batches/Astra-Language-0.12.0-dev-darwin-arm64.zip) | [Runtime ZIP](https://github.com/brunokamino/Portofolio/releases/download/astra-0.12.0-dev-batches/Astra-Runtime-0.12.0-dev-darwin-arm64.zip) | [Python ZIP](https://github.com/brunokamino/Portofolio/releases/download/astra-0.12.0-dev-batches/Astra-Python-0.12.0-dev-darwin-arm64.zip) |

Use **Runtime** para executar scripts com o mesmo motor da edição completa. Escolha **Python** para chamar a Astra a partir de um programa Python.

[Ver a prévia do PR #25](https://github.com/brunokamino/Portofolio/releases/tag/astra-0.12.0-dev-batches) · [Baixar SHA256SUMS](https://github.com/brunokamino/Portofolio/releases/download/astra-0.12.0-dev-batches/SHA256SUMS) · [Todas as versões](https://github.com/brunokamino/Portofolio/releases)

### Primeira execução

**Já usa a prévia anterior?** Várias prévias têm o mesmo número de versão. [Instale a nova em outra pasta](Astra-Lang/docs/INSTALACAO.md#instalar-ao-lado-da-prévia-anterior) e preserve seus projetos.

1. Extraia o ZIP inteiro em uma pasta nova.
2. Para Language ou Runtime, abra o `.exe` no Windows ou execute o `.run` no Linux e no macOS. O pacote Python funciona na pasta extraída.
3. Na pasta instalada ou portátil, rode o exemplo dos pagamentos. O resultado esperado é `250.0`.

| Ambiente | Comando |
| --- | --- |
| Windows · PowerShell | `.\astra.exe run examples/total.astra` |
| Linux ou macOS · Terminal | `./astra run examples/total.astra` |
| Pacote Python | `python astra_runtime.py examples/total.astra` |

Os instaladores são experimentais e não têm assinatura de distribuidor. Consulte o [guia de instalação, verificação e atualização](Astra-Lang/docs/INSTALACAO.md).

### Experimente os métodos e diálogos

A edição Language inclui os [exemplos de métodos e janelas](Astra-Lang/docs/METODOS_E_JANELAS.md). No PowerShell, dentro da pasta instalada, use estes comandos.

```powershell
.\astra.exe run examples/metodos.astra
.\astra.exe run examples/dialogos/decisao.astra --gui
```

O primeiro exemplo imprime `55`. O segundo abre uma janela com as ações **Aprovar** e **Revisar** e requer Tcl/Tk 8.6 ou superior. No Linux ou macOS, use `./astra` no lugar de `.\astra.exe`.

## Últimas cinco versões

| Versão em desenvolvimento | Principais mudanças |
| --- | --- |
| **0.12.0** | [PR #31 em testes](#baixar-astra) com reutilização de processos e compilação incremental, [AstraUI e projetos locais no código-fonte](Astra-Lang/docs/PROJETOS_UI.md), AstraNum, SQLite com objetos, diálogos Tk, somas em lotes e JIT opcional com Cranelift |
| **0.11.0** | Atualização e restauração de instalações, projeções com índices de linha compactos |
| **0.10.0** | Métodos de classe, fábricas herdadas com `super()` e campos mais compactos |
| **0.9.0** | Compreensões, consultas, operações vetoriais e laços paralelos isolados |
| **0.8.0** | Declarações com `vars:`, valor padrão com `??`, encadeamento com `|>` e expressões multilinha |

[Histórico completo](Astra-Lang/CHANGELOG.md) · [Exemplos de classes, SQLite e API](Astra-Lang/docs/APLICACOES.md)

## Desempenho da Astra, CPython e Rust

### Compilação padrão dos instaladores · #24 → #25

Nas duas rodadas, atualizar uma lista ficou **2,75× a 2,88×** mais rápido. Somar o retorno de um método de contador ficou **2,56× a 2,87×** mais rápido. A VM agora identifica as duas adições uma vez por lote de até 256 iterações e verifica cada soma antes de gravar o lote.

Cada linha compara 10 milhões de iterações no mesmo computador. Os tempos são medianas em milissegundos e incluem a inicialização do processo. Quanto menor, melhor.

| Operação · CPU AMD EPYC | Astra #24 | Astra #25 | CPython 3.14.4 | Rust 1.100.1 | Ganho sobre #24 | Python / Astra #25 | Astra #25 / Rust |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Atualização de lista · 7763 | 54,329 | 19,776 | 1769,868 | 15,966 | 2,75× | 89,50× | 1,24× |
| Método de contador · 7763 | 50,591 | 19,795 | 1321,254 | 10,483 | 2,56× | 66,75× | 1,89× |
| Atualização de lista · 9V74 | 47,395 | 16,468 | 1415,539 | 12,461 | 2,88× | 85,96× | 1,32× |
| Método de contador · 9V74 | 44,381 | 15,489 | 1104,156 | 9,331 | 2,87× | 71,29× | 1,66× |

Em Linux x64, cada programa passou por uma rodada de aquecimento e sete medições em ordem alternada. A saída foi idêntica nos quatro executáveis. Rust foi compilado com otimizações e verificação de estouro. Os resultados descrevem estes dois laços de inteiros. Compare os tempos dentro de cada linha.

[Rodada 1](https://github.com/brunokamino/Portofolio/actions/runs/50681571809) · [Rodada 2](https://github.com/brunokamino/Portofolio/actions/runs/50681765847) · [Amostras em JSON](Astra-Lang/docs/desempenho-lotes.json) · [Código da lista](Astra-Lang/benchmarks/collections.astra) · [Código do contador](Astra-Lang/benchmarks/objects.astra)

Os [ZIPs](#baixar-astra) usam a compilação padrão sem JIT. O [comparador](Astra-Lang/tools/performance.py) aceita `--batches` para medir listas e métodos com essa configuração.

### JIT opcional na revisão #24

| Operação | Astra #23 | Astra #24 com JIT ativo | CPython 3.15.3 | Rust 1.100.1 | Ganho sobre #23 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Função de um argumento | 354,355 | 17,510 | 1.658,198 | 5,997 | 20,24× |
| Função de três argumentos | 781,689 | 17,253 | 1.681,945 | 7,664 | 45,31× |

No segundo caso, o CPython levou 97,49 vezes o tempo da Astra e a Astra levou 2,25 vezes o tempo do Rust. A VM compilou uma função pura de inteiros. Leituras de métodos com três classes ficaram 3,3% mais lentas em um teste separado. Os ganhos dependem do programa.

Para repetir o exemplo com JIT, execute na pasta `Astra-Lang` em Linux x64.

```bash
cargo build --release --locked -p astra --features jit
./target/release/astra run examples/reducao_jit.astra --jit --stats
```

[Resultados, limites e metodologia do JIT](Astra-Lang/docs/DESEMPENHO_JIT.md) · [Memória e desempenho da VM](Astra-Lang/docs/MEMORIA.md)

### Da 0.11 à 0.12

O comando `check` levou **21,0% menos tempo** para verificar 3.000 atualizações de atributo, de 5,591 para 4,416 ms. A redução foi de 15,2% com 4.000 identificadores e de 13,2% com 2.500 alterações de uma chave textual. Essas [31 medições por cenário](Astra-Lang/docs/F17_F19.md) avaliam a verificação do código antes da execução.

## Documentação da Astra

| Assunto | Onde encontrar |
| --- | --- |
| Aplicativos | [Abas, formulários e paginação](Astra-Lang/docs/PROJETOS_UI.md#abas-personalização-e-paginação) · [Pacotes e distribuição](Astra-Lang/docs/PROJETOS_UI.md) |
| Linguagem | [Visão geral](Astra-Lang/) · [Manual em português](Astra-Lang/docs/GUIA_PT_BR.md) · [Exemplos](Astra-Lang/examples/) |
| Arquitetura | [Evolução do lexer, parser e máquina virtual](Astra-Lang/docs/ARCHITECTURE.md) · [Código Rust](Astra-Lang/crates/) |
| Dados | [Objetos e SQLite](Astra-Lang/docs/OBJETOS32.md) · [Matrizes com AstraNum](Astra-Lang/docs/ASTRANUM.md) |
| Desempenho | [Astra e CPython](Astra-Lang/docs/BENCHMARKS.md) · [AstraNum e NumPy](Astra-Lang/validation/f28/REVISAO.md) |
| Desenvolvimento | [Histórico](Astra-Lang/CHANGELOG.md) · [Roadmap](Astra-Lang/docs/ROADMAP.md) · [Como gerar os ZIPs](Astra-Lang/docs/RELEASE.md) |
