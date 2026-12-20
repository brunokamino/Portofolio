# Astra 0.12-dev e CPython · 19/12/2026

[Resultados atuais com JIT, Python e Rust](DESEMPENHO_JIT.md) · [Início](../README.md) · [Registradores, vetores e JIT](REGISTERS.md) · [Astra e Rust nativo, 1 a 10 milhões de iterações](RUST_NATIVE.md) · [Amostras em JSON](benchmark-012.json) · [Execução do CI](https://github.com/brunokamino/Portofolio/actions/runs/50555540514) · [Código medido](https://github.com/brunokamino/Portofolio/tree/7895ec17ce91adab4a2965d12dbbe03fba03eb06/Astra-Lang)

O CPython levou de **2,27 a 2,67 vezes** o tempo da Astra nos cinco programas de trabalho no Windows, **2,77 a 3,89 vezes** no Linux e **3,99 a 5,20 vezes** no macOS. A linha de inicialização fica fora desses intervalos. Cada comparação usa o mesmo ambiente para os dois executáveis.

![Tempos medianos em Linux](benchmark-linux.svg)

## Como ler os resultados

O [script de benchmark](../tools/benchmark.py) executou os programas em processos separados, alternou a ordem dos executáveis e comparou a saída com a referência a cada rodada. As tabelas mostram a mediana de 21 rodadas em milissegundos. A última coluna divide o tempo do Python pelo da Astra antes do arredondamento. Um fator de 3× significa que o Python levou o triplo do tempo.

## Linux x64 · CPython 3.12.16

[Registro de execução](https://github.com/brunokamino/Portofolio/actions/runs/50555540514/job/155994013624)

| Programa | Astra (ms) | CPython (ms) | Python / Astra |
| --- | ---: | ---: | ---: |
| Aritmética | 4,38 | 16,35 | 3,73× |
| Funções | 6,23 | 18,98 | 3,05× |
| Coleções | 8,12 | 22,52 | 2,77× |
| Dicionários | 3,94 | 15,32 | 3,89× |
| Objetos | 4,82 | 14,28 | 2,96× |
| Inicialização | 1,30 | 9,14 | 7,03× |

## Windows x64 · CPython 3.12.10

[Registro de execução](https://github.com/brunokamino/Portofolio/actions/runs/50555540514/job/155994013946)

| Programa | Astra (ms) | CPython (ms) | Python / Astra |
| --- | ---: | ---: | ---: |
| Aritmética | 10,31 | 27,54 | 2,67× |
| Funções | 12,00 | 31,12 | 2,59× |
| Coleções | 14,65 | 34,10 | 2,33× |
| Dicionários | 10,21 | 25,35 | 2,48× |
| Objetos | 10,93 | 24,79 | 2,27× |
| Inicialização | 6,15 | 17,55 | 2,85× |

## macOS ARM64 · CPython 3.12.10

[Registro de execução](https://github.com/brunokamino/Portofolio/actions/runs/50555540514/job/155994013851)

| Programa | Astra (ms) | CPython (ms) | Python / Astra |
| --- | ---: | ---: | ---: |
| Aritmética | 6,79 | 35,31 | 5,20× |
| Funções | 8,98 | 41,33 | 4,60× |
| Coleções | 8,62 | 39,42 | 4,57× |
| Dicionários | 6,76 | 26,99 | 3,99× |
| Objetos | 6,18 | 25,17 | 4,07× |
| Inicialização | 5,14 | 26,59 | 5,17× |

## Programas medidos

Cada teste usa o mesmo arquivo `.astra` nas duas linguagens. O programa de medição confere se as saídas coincidem antes de comparar os tempos. Abra um caso para ver o código exato, a saída esperada e a mediana em Linux x64.

<details>
<summary><strong>Aritmética</strong> · Somar 100 mil termos</summary>

```python
total = 0
for i in range(100000):
    total = total + (i % 97) * 3
print(total)
```

Saída esperada → `14399055`

[Abrir o programa](../benchmarks/arithmetic.astra) · Astra **4,38 ms** · CPython **16,35 ms**

</details>

<details>
<summary><strong>Funções</strong> · Chamar uma função 100 mil vezes</summary>

```python
def calculate(x):
    return x * 3 + 7
total = 0
for i in range(100000):
    total = total + calculate(i)
print(total)
```

Saída esperada → `15000550000`

[Abrir o programa](../benchmarks/calls.astra) · Astra **6,23 ms** · CPython **18,98 ms**

</details>

<details>
<summary><strong>Coleções</strong> · Atualizar cinco posições de uma lista</summary>

```python
data = [1, 2, 3, 4, 5]
total = 0
for i in range(100000):
    idx = i % 5
    data[idx] = data[idx] + 1
    total = total + data[idx]
print(total, data[0], data[4])
```

Saída esperada → `1000350000 20001 20005`

[Abrir o programa](../benchmarks/collections.astra) · Astra **8,12 ms** · CPython **22,52 ms**

</details>

<details>
<summary><strong>Dicionários</strong> · Acumular valores e contar registros</summary>

```python
data = {"value": 0, "count": 0}
for i in range(50000):
    data["value"] = data["value"] + i % 97
    data["count"] = data["count"] + 1
print(data["value"], data["count"])
```

Saída esperada → `2398830 50000`

[Abrir o programa](../benchmarks/dictionaries.astra) · Astra **3,94 ms** · CPython **15,32 ms**

</details>

<details>
<summary><strong>Objetos</strong> · Chamar o método de um contador</summary>

```python
class Counter:
    def __init__(self, initial):
        self.value = initial
    def add(self, amount):
        self.value = self.value + amount
        return self.value

counter = Counter(0)
total = 0
for i in range(50000):
    total = total + counter.add(i % 5)
print(total, counter.value)
```

Saída esperada → `2499950000 100000`

[Abrir o programa](../benchmarks/objects.astra) · Astra **4,82 ms** · CPython **14,28 ms**

</details>

<details>
<summary><strong>Inicialização</strong> · Abrir o processo e imprimir 42</summary>

```python
print(42)
```

Saída esperada → `42`

[Abrir o programa](../benchmarks/startup.astra) · Astra **1,30 ms** · CPython **9,14 ms**

</details>

## Busca em texto

Este ensaio acompanhou a evolução da biblioteca de expressões regulares da Astra. O programa busca sequências de algarismos 800 vezes. Ao final, imprime a quantidade de grupos encontrados na última busca e o segundo grupo.

```python
import re
for i in range(800):
    hits = re.findall("[0-9]+", "pedido125 lote227 e 98")
print(len(hits),hits[1])
```

A saída é `3 227`. O Python serviu de referência para conferir essa resposta. Os tempos abaixo comparam duas etapas da Astra, com 15 medições por etapa.

| Operação | Astra F20 | Astra F25 | Redução de tempo |
| --- | ---: | ---: | ---: |
| Extrair grupos com `re.findall` | 26,982 ms | 2,505 ms | 90,7% |

[Programa de medição](../tools/measure_f25.py) · [Dados originais](../validation/f21-f25/stdlib.json) · [Método e demais operações](../validation/f21-f25/REVISAO.md)

## Quando a biblioteca muda o resultado

Em [F28](../validation/f28/REVISAO.md), o produto de matrizes 256 × 256 com três laços em CPython 3.15.3 levou 1.870,226 ms de cálculo. A Astra com `dot` sobre listas levou 469,428 ms. A biblioteca nativa AstraNum com uma thread levou 3,499 ms e o NumPy 2.3.5 em CPython 3.12.16 levou 1,239 ms. Nesse ensaio o NumPy já tinha a saída alocada. O tempo total do processo foi de 33,90 ms na AstraNum e 76,65 ms no NumPy, incluindo a preparação e a importação.

Em 1024 × 1024, ambas as bibliotecas alocaram a saída durante o cálculo. Com quatro threads solicitadas, o NumPy levou 18,49 ms contra 56,79 ms da AstraNum. O processo completo consumiu 94,23 ms no NumPy e 127,68 ms na AstraNum. O pico de memória residente foi menor na AstraNum, 27,66 MiB contra 47,68 MiB. Esse ensaio é independente dos testes da CLI.

## Reproduzir

Na pasta `Astra-Lang`, com Rust estável e Python 3.12, execute os comandos abaixo.

```sh
cargo build --locked --release --workspace
python tools/benchmark.py --skip-build --runs 21 --json target/benchmark-local.json
```

Os executores do GitHub são compartilhados. A inicialização pesa mais nos exemplos curtos. Uma aplicação longa, outras bibliotecas e outro hardware podem alterar os resultados. Evite comparar diretamente tempos absolutos de máquinas diferentes.
