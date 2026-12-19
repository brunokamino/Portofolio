# Astra 0.12-dev e CPython · 19/12/2026

[Início](../README.md) · [Amostras em JSON](benchmark-012.json) · [Execução do CI](https://github.com/brunokamino/Portofolio/actions/runs/50555540514) · [Código medido](https://github.com/brunokamino/Portofolio/tree/7895ec17ce91adab4a2965d12dbbe03fba03eb06/Astra-Lang)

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
