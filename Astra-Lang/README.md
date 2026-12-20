<h1 align="center">Astra</h1>
<p align="center">
  Uma linguagem para automatizar tarefas e transformar dados.<br>
  <strong>0.12.0-dev · Versão experimental</strong>
</p>
<p align="center">
  <a href="../README.md#baixar-astra">Baixar a Astra</a> ·
  <a href="docs/GUIA_PT_BR.md">Aprender a linguagem</a> ·
  <a href="docs/BENCHMARKS.md">Ver testes de desempenho</a>
</p>

[Como a Astra reduziu o consumo de memória e acelerou laços de 100 milhões de iterações](docs/MEMORIA.md) · Resultados da versão em desenvolvimento. Os ZIPs continuam na edição do PR #20.

## Qual é a diferença entre zero e um valor ausente?

Você recebe três registros. O primeiro vale 150, o segundo está sem valor e o terceiro vale zero. A regra é preencher com 100 apenas o valor ausente. O total deve ser **250**. Se você substituir o zero também, chega a 350.

É um bom jeito de conhecer a Astra. Quem já usa Python reconhece a lista, a função e o laço. Dois operadores mudam a forma de ler a transformação.

**Em Astra** · [Abrir o exemplo](examples/total.astra)

```python
import math

pagamentos = [150, None, 0]
total = [x ?? 100 for x in pagamentos] |> math.fsum
print(total)
```

**Em Python**

```python
import math

pagamentos = [150, None, 0]
total = math.fsum([100 if x is None else x for x in pagamentos])
print(total)
```

Os dois programas imprimem `250.0`. Para ler a linha central da Astra, siga os dados da esquerda para a direita.

| Trecho | O que acontece | Resultado |
| --- | --- | --- |
| `x ?? 100` | Usa 100 somente quando `x` é `None` | O zero continua valendo zero |
| `[x ?? 100 for x in pagamentos]` | Aplica a regra a cada pagamento | `[150, 100, 0]` |
| `\|> math.fsum` | Envia a lista para a função de soma | `250.0` |

<details>
<summary><strong>Executar o exemplo no meu computador</strong></summary>

Escolha a [edição completa](../README.md#baixar-astra), extraia o ZIP e siga o [guia de instalação](docs/INSTALACAO.md). Na pasta instalada, execute o comando do seu sistema.

| Ambiente | Comando |
| --- | --- |
| Windows · PowerShell | `.\astra.exe run examples/total.astra` |
| Linux ou macOS · Terminal | `./astra run examples/total.astra` |
| Pacote portátil para Python | `python astra_runtime.py examples/total.astra` |

O executável da Astra já inclui o compilador e a máquina virtual, ambos escritos em Rust. Para rodar arquivos `.astra` diretamente, não é preciso instalar o Python. Os instaladores experimentais ainda não têm assinatura de distribuidor.

</details>

## O que funciona igual em Python?

Imagine que um sistema envie o pedido, o lote e a quantidade em um único campo de texto. Como recuperar o lote sem depender da posição exata de cada caractere?

```python
import re

texto = "pedido125 lote227 e 98"
numeros = re.findall("[0-9]+", texto)
print(numeros[1])
```

Esse código funciona nas duas linguagens. A expressão `[0-9]+` encontra cada sequência de algarismos. O resultado é `["125", "227", "98"]`. Como a contagem começa em zero, `numeros[1]` devolve o segundo grupo, **227**.

No [teste original de processamento de texto](docs/BENCHMARKS.md#busca-em-texto), repetimos a busca 800 vezes. Entre as etapas F20 e F25 da Astra, a mediana caiu de **26,982 ms para 2,505 ms**. Essa redução de 90,7% mede a evolução da própria Astra.

## E quando as duas executam o mesmo arquivo?

O [teste de funções](benchmarks/calls.astra) chama a mesma função 100 mil vezes. A Astra e o Python executam este arquivo sem mudar uma linha.

```python
def calculate(x):
    return x * 3 + 7
total = 0
for i in range(100000):
    total = total + calculate(i)
print(total)
```

Ambos imprimiram `15000550000`. Em Linux x64, a Astra levou **6,23 ms** e o CPython 3.12.16 levou **18,98 ms**. O gráfico mostra como a diferença variou conforme a tarefa.

![Tempos medianos em Linux para aritmética, funções, coleções, dicionários, objetos e inicialização](docs/benchmark-linux.svg)

Cada barra representa a mediana de 21 execuções, incluindo a abertura do processo. Esse custo pesa bastante em programas curtos. Em outro teste, com matrizes de 1.024 × 1.024 e paralelismo configurado para quatro threads, o NumPy terminou o cálculo em **18,49 ms** e a AstraNum em **56,79 ms**.

[Ver os seis programas e suas saídas](docs/BENCHMARKS.md#programas-medidos) · [Comparar Linux, Windows e macOS](docs/BENCHMARKS.md) · [Consultar o teste de matrizes](validation/f28/REVISAO.md)

## Como a Astra entende o que você escreveu?

Em `total = 2 + 3 * 4`, a multiplicação aparece por último e precisa acontecer primeiro. Quem toma essa decisão é o **analisador sintático**. Ele organiza a expressão em uma árvore antes de o compilador gerar as instruções.

```mermaid
flowchart TD
    A["Guardar em total"] --> B["Somar"]
    B --> C["2"]
    B --> D["Multiplicar"]
    D --> E["3"]
    D --> F["4"]
```

O analisador léxico identifica os nomes, números e operadores. O analisador sintático define a relação entre eles. O compilador traduz essa estrutura em instruções, e a máquina virtual executa o programa. Ao final, `total` vale **14**.

A primeira versão já fazia essa conta. Hoje a máquina virtual também gerencia chamadas, reaproveita memória e escolhe caminhos de execução mais rápidos para operações frequentes. [Acompanhe o cálculo na pilha e compare o código em Rust da 0.1 com o da 0.12](docs/ARCHITECTURE.md).

## Para onde seguir?

- **Criar uma janela** · [Ligar dois botões aos métodos de um pedido](docs/METODOS_E_JANELAS.md) e acompanhar como a máquina virtual seleciona a função de cada classe. Os exemplos estão na [edição completa do PR #20](https://github.com/brunokamino/Portofolio/releases/tag/astra-0.12.0-dev-pr20).
- **Trabalhar com dados** · [Agrupar pagamentos por carteira](docs/GUIA_PT_BR.md#relatorio), [consultar SQLite](docs/OBJETOS32.md) ou [multiplicar matrizes](docs/ASTRANUM.md).
- **Aprender a sintaxe** · [Ler o guia em português](docs/GUIA_PT_BR.md) e [explorar programas completos](examples/).
- **Acompanhar o projeto** · [Consultar as mudanças por versão](CHANGELOG.md) e [ver os planos para a versão 1.0](docs/ROADMAP.md).

<details>
<summary><strong>Como a linguagem evoluiu da 0.9 até a 0.12?</strong></summary>

| Versão | Novidades |
| --- | --- |
| **0.12** | [AstraNum](docs/ASTRANUM.md), [objetos e consultas SQLite](docs/OBJETOS32.md), verificação de tipos e [leitura em lotes](docs/NATIVAS.md) |
| **0.11** | [Atualização e restauração de instalações](docs/INSTALACAO.md) e métodos de classe em laços paralelos |
| **0.10** | [Métodos de classe, herança e armazenamento compacto de campos](docs/F15.md) |
| **0.9** | [Consultas, operações vetoriais e laços paralelos](docs/ASTRA_09.md) |

</details>

<details>
<summary><strong>Compilar a Astra e encontrar os arquivos do projeto</strong></summary>

Com Rust estável e Cargo, execute na raiz do repositório.

```sh
cd Astra-Lang
cargo build --locked --release
cargo run --locked --release -p astra -- run examples/total.astra
cargo test --locked --workspace
```

O executável fica em `target/release/`. A pasta [crates](crates/) reúne a implementação em Rust. Consulte [ferramentas](tools/), [instaladores](installer/), [extensão para VS Code](editors/vscode/) e [instruções para gerar os ZIPs](docs/RELEASE.md).

O compilador gera instruções no formato ASTC 9. A máquina virtual lê versões de 1 a 9. Recompile seus programas para usar as regras atuais de `super` e genéricos. Use `--types` para verificar as anotações durante a execução. Execute apenas código confiável. A opção `--max-steps` limita instruções e não isola o processo.

</details>
