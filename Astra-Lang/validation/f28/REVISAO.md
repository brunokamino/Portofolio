# F28 · AstraNum em Rust

19/12/2026, Brasília (UTC−3). Linux x86-64, AMD EPYC 9V74, host compartilhado. Compilação release, Rust 1.100.1. Os tempos abaixo são medianas. O [manual](../../docs/ASTRANUM.md) contém exemplos e limites.

## Diário técnico

| Horário | Alteração ou revisão |
|---|---|
| 14h38–14h39 | Separação da F27 para controle de regressão. Registro do módulo astranum, tipo de valor da VM, verificador, coleta, parâmetros e estatísticas de bytes. |
| 14h40–14h41 | Implementação dos buffers contíguos, vistas, produto interno, promoção numérica, broadcasting e multiplicação por blocos em Rust. |
| 14h41–14h42 | Revisão de estouro, cobrança de passos e tentativa única após coleta quando a reserva excede o orçamento. Verificação da saída do exemplo e das instruções SIMD mulpd e addpd no executável Linux x64. |
| 14h42–14h44 | Ensaio de matrizes de 64 a 256, 243 medições em processos separados. Conferência de resultados retangulares com NumPy e dez testes de integração. |
| 14h44–14h45 | Regressão contra a F27, suíte de release, compilação cruzada e execução em Rust 1.74. Testes adicionais de 512 e 1024, com nova rodada incluindo NumPy com quatro threads solicitadas. |
| 14h46 | Conferência dos exemplos da referência, dos arquivos de resultados e das diferenças de alocação. |

## Produto matricial de float64

[243 amostras](matrix.json) em nove rodadas com ordem rotativa. Antes de cada conjunto, uma execução compara todas as células com CPython 3.15.3. Nas rodadas cronometradas, o programa verifica as somas de cada linha. Entradas inteiras representáveis em float64. O NumPy 2.3.5 disponível roda em CPython 3.12.16 com uma thread solicitada. O ensaio inclui o protótipo denso isolado da F27.

| Cálculo em ms | 64×64 | 128×128 | 256×256 |
|---|---:|---:|---:|
| CPython, três laços | 28,008 | 244,343 | 1.870,226 |
| Astra, sum sobre produto vetorial | 14,137 | 112,744 | 950,147 |
| Astra, dot nas listas | 7,307 | 58,157 | 469,428 |
| AstraNum matmul, 1 thread | 0,069 | 0,458 | 3,499 |
| AstraNum matmul, 4 threads | 0,481 | 0,595 | 1,997 |
| NumPy matmul | 0,015 | 0,159 | 1,239 |

A comparação entre sum e dot usa a mesma matriz B construída por colunas. No matmul, B é construída na ordem original. O relógio interno do matmul começa com os arrays prontos e inclui a criação da saída na Astra. Nesse ensaio o NumPy recebe uma saída pré-alocada. Os tempos completos abaixo incluem importação, criação de dados, conversão, cálculo e saída. A conversão das listas passa a ter peso significativo.

| Processo 256×256 | Tempo total em ms | CPU em ms | Pico RSS em MiB | Alocações na VM | Coletas |
|---|---:|---:|---:|---:|---:|
| Astra vetorial | 985,09 | 984,57 | 18,63 | 67.075 | 89 |
| Astra dot | 500,10 | 499,72 | 10,88 | 1.539 | 4 |
| AstraNum 1 thread | 33,90 | 32,98 | 12,50 | 1.286 | 4 |
| AstraNum 4 threads | 32,63 | 32,09 | 12,52 | 1.286 | 4 |
| NumPy 1 thread | 76,65 | 76,47 | 23,48 | — | — |

O dot eliminou exatamente uma lista por célula nos três tamanhos, incluindo 65.536 listas em 256×256. Os três buffers de matmul chegaram a 1.572.864 bytes em 256×256. As alocações incluem os objetos de preparação e de conversão para listas após o cálculo. O RSS cobre o processo inteiro e não equivale à soma de bytes dos arrays. Os contadores da VM não medem cada reserva interna de Rust.

## Matrizes maiores

[64 amostras](large.json) em oito rodadas com uma execução extra para aquecimento. Este segundo ensaio usa broadcasting para construir as entradas e evita materializar listas com mais de 100 mil elementos. Em cada execução comparamos a soma e 31 posições contra o NumPy. Não houve divergências nessa amostra. Ambas as bibliotecas criam a saída dentro da janela cronometrada. O número de threads do NumPy é solicitado por variáveis de ambiente, sujeito ao backend instalado.

| Dimensão e motor | Cálculo em ms | Processo em ms | CPU em ms | Pico RSS em MiB |
|---|---:|---:|---:|---:|
| 512 · AstraNum 1 | 23,77 | 42,57 | 42,38 | 9,52 |
| 512 · AstraNum 4 | 7,95 | 30,29 | 44,44 | 9,58 |
| 512 · NumPy 1 | 6,05 | 74,41 | 72,85 | 25,99 |
| 512 · NumPy 4 | 2,44 | 76,26 | 239,72 | 26,63 |
| 1024 · AstraNum 1 | 190,54 | 262,99 | 262,82 | 27,76 |
| 1024 · AstraNum 4 | 56,79 | 127,68 | 257,10 | 27,66 |
| 1024 · NumPy 1 | 43,89 | 112,03 | 111,77 | 46,15 |
| 1024 · NumPy 4 | 18,49 | 94,23 | 314,94 | 47,68 |

Em 1024, quatro threads reduziram o tempo de cálculo da AstraNum por um fator de 3,35. O NumPy com quatro threads solicitadas completou o cálculo em cerca de um terço do tempo da AstraNum. Em 64 e 128 o custo de criar threads superou o benefício. O padrão continua em uma thread.

## Validação da implementação

- Teste diferencial com semente 28, 192 multiplicações e 41.664 células verificadas. Abrange dimensões retangulares, quatro orientações de entrada, matrizes inteiras, fracionárias e mistas, e 1, 2, 4 ou 8 threads. Igualdade exata entre contagens de threads. Contra NumPy, igualdade para inteiros e tolerâncias absoluta e relativa de 1e-12 para floats.
- Suíte Linux com 643 testes em debug e 643 em release. Outros 643 testes em Rust 1.74.0 com dependências locais offline. Clippy com avisos fatais e formatação aprovados. Foram compilados 26 exemplos e comparados 25 em três modos. Dos 22 trechos do guia, 21 tiveram a saída validada. Os dois exemplos gráficos ficam fora da execução automática.
- Compilação cruzada com cargo check para Windows GNU x64 e macOS arm64 aprovada. Execução nativa nessas plataformas continua pendente.
- [Regressão de 51 rodadas](regression.json) contra a F27 no mesmo host. Mudança de tempo de +1,43% em aritmética, +1,83% em chamadas, +1,08% em coleções, +0,17% em dicionários, +0,50% em objetos e −3,33% na inicialização. Todos dentro de 5%.

## Reprodução

Em Linux, use cc, Rust e Python com NumPy. PY315 aponta para o CPython 3.15.3 e BASE para o executável de release da F27. Os programas de validação exigem Python e NumPy. A biblioteca integrada usa apenas Rust.

~~~sh
python tools/release_check.py
cargo +1.74.0 test --locked --workspace
cargo check --locked --workspace --target x86_64-pc-windows-gnu
cargo check --locked --workspace --target aarch64-apple-darwin
OPENBLAS_NUM_THREADS=1 python tools/stress/check_astranum.py
python tools/stress/matrix.py --astranum --runs 9 --python "$PY315" --json matrix.json
python tools/stress/large.py > large.json
python tools/benchmark.py --skip-build --baseline-exe "$BASE" --runs 51 --python-exe "$PY315" --json regression.json
objdump -Cd target/release/astra | sed -n '/<astra_vm::heap::astranum::kernel::contiguous>:/,/^$/p'
~~~
