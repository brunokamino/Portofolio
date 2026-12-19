# Diário de alterações, revisão e testes · F21–F25

Todas as entradas usam 19 de dezembro de 2026 e o horário de Brasília (UTC−03:00). A referência é a F20 do PR #5, commit b551ba3a528878c4a5a20b122c191ffccdc4d0c4 do Portofolio. Versão experimental 0.12.0. [Guia, código de exemplo e limitações](../../docs/F21_F25.md).

## Registro cronológico

| Data e hora | Etapa e alteração | Revisão e evidência |
|---|---|---|
| 19/12/2026 13:35 | Referência | Confirmação da F20, cópia do binário release, restauração de Rust 1.100.1 e dependências travadas |
| 19/12/2026 13:36 | F21 · extremos em listas e intervalos | 3 testes de empate, ordem, limites, erro e orçamento. O roteiro inicial de desempenho usava json.py, que ocultava o módulo do CPython. Alterado para case_json.py e conferidos JSON e CSV |
| 19/12/2026 13:37–13:38 | F22 · verificações de coleções e chamadas diretas | 7 testes cumulativos e 8 da F18. Conferidos literais inválidos, argumento nomeado, alteração de lista antes de chamada e reatribuição de função |
| 19/12/2026 13:38–13:39 | F23 · enum, match e genéricos | 11 testes cumulativos e 16 da F19. Inclui retorno incompatível, herança de método, classes distintas e enum inválido |
| 19/12/2026 13:39 | F24 · partição por índice | 13 testes cumulativos. Comparadas as saídas sequencial e paralela em intervalos vazios, negativos e próximos do limite i64. Carga de 100.000 entradas e rejeição de 100.001 |
| 19/12/2026 13:40 | F25 · sete APIs e revisão das operações existentes | [Primeira medição](initial.json). A redução do vetor auxiliar deixou fsum e fmean mais lentas. A primeira referência da mediana verificava uma faixa imprecisa. A medição final exige o valor correto 49996,5 |
| 19/12/2026 13:40–13:41 | F25 · separar produto e soma, iterar range diretamente | [Segunda medição](review.json). Melhoraram os intervalos, mas a média de lista e a mediana ordenada ainda regrediram |
| 19/12/2026 13:41 | F25 · conversão numérica inline e mediana de range por índice | [Revisão direcionada](review-list.json). Média de lista de 15,30 para 10,07 ms e mediana ordenada de 7,04 para 1,17 ms. Adotado ASTC 6 para distinguir as novas classes |
| 19/12/2026 13:41–13:42 | Revisão de exemplos, testes e Clippy | Corrigidos a quebra de linha do CSV, a expectativa de aspas no teste de regex e a posição de um bloco Rust após o módulo de testes. 18 testes cumulativos aprovados |
| 19/12/2026 13:42 | Regressão no parser em debug | O teste parser_limits_large_expressions_and_blocks estourou a pilha. A leitura de assinaturas e enumerações foi separada do processamento recursivo de blocos. O mesmo teste passou sem elevar o limite da pilha |
| 19/12/2026 13:42–13:43 | Primeira validação integral | 624 testes por configuração. Leitura de um ASTC 5 real, execução de bibliotecas25.astc e recusa do ASTC 6 pela F20 confirmadas |
| 19/12/2026 13:43–13:44 | Primeira revisão de desempenho | [13 cargas](final.json), [31 rodadas gerais](general.json) e [101 rodadas](recheck.json). O teste geral detectou regressões de 6,8% em dicionários e 6,7% na inicialização na segunda série |
| 19/12/2026 13:44–13:45 | Atualização de inteiro no mesmo dicionário e chave | Caminho especializado com retorno à execução normal em erro. O 19º teste compara saída, instruções e erro com e sem especialização. [Dicionários melhoraram 13,3%](optimized.json), mas chamadas e inicialização ultrapassaram 5% |
| 19/12/2026 13:46 | Revisão da compilação e de objetos | [Uma unidade de geração de código na VM](profile.json) melhorou a inicialização, mas objetos ficaram 6% mais lentos. Uma comparação de ordem dos processos também apresentou variação, insuficiente para atribuir a regressão só à ordem |
| 19/12/2026 13:46–13:47 | Leitura de campo local sem empilhar o receptor temporário | [Teste geral intermediário](general-final.json) com melhora de 5,4% em objetos e de 10% em dicionários. Inicialização ainda acima do limite. [Operações intermediárias](libraries.json) |
| 19/12/2026 13:47–13:48 | Medição de controle com os binários copiados para a mesma pasta e uma unidade de geração de código na VM | [Seis cenários gerais](gate.json) dentro do limite de 5%. [Cenários direcionados](paired.json) detectaram regressão de 39,1% em statistics.mean de listas. A suíte intermediária passou com 625 testes por configuração |
| 19/12/2026 13:48 | Revisão final da conversão numérica | A função de conversão foi mantida dentro do laço com inline(always). A soma compensada, as validações e a divisão antes de acumular foram preservadas. Nova medição de listas, intervalos, paralelismo, regex, CSV e JSON |

## Como reproduzir

Em Linux x64, gerar a referência release da F20 em outra árvore de trabalho. Os nomes abaixo representam cópias dos dois executáveis na mesma pasta. Nenhum dado do diretório target deve ser versionado.

```sh
cargo build --locked --release
mkdir -p /tmp/compare25/release
cp /tmp/base20 /tmp/compare25/release/base2
cp target/release/astra /tmp/compare25/release/astra
python tools/measure_f25.py /tmp/compare25/release/base2 /tmp/compare25/release/astra list_mean extrema parallel regex median mean fsum sorted_median findall variance csv_batch json csv > /tmp/stdlib.json
CARGO_TARGET_DIR=/tmp/compare25 python tools/benchmark.py --skip-build --baseline-exe /tmp/compare25/release/base2 --runs 101 --json /tmp/timing.json
python tools/release_check.py
cargo +1.74.0 test --locked --workspace
cargo check --locked --workspace --target x86_64-pc-windows-gnu
cargo check --locked --workspace --target aarch64-apple-darwin
```

O teste com Rust 1.74.0 usou dependências locais geradas por cargo vendor a partir do mesmo Cargo.lock. O roteiro de lançamento executa verificações estruturais, testes do próprio benchmark, formatação, Clippy com avisos tratados como erros, testes Rust e exemplos. A comparação com executáveis reais é separada do modo reference-only.

## Resultados da candidata

Medianas de processos completos, incluindo inicialização. Na suíte direcionada, o script alterna as duas versões após aquecimento e confere a saída contra o CPython. O programa paralelo de referência é sequencial em Python. São 15 amostras de tempo e 7 leituras independentes do pico residente observado em /proc por versão. Em processos curtos o pico observado pode ficar abaixo do real. A variação é calculada sobre a F20. Um valor negativo representa redução do tempo.

### Operações direcionadas · 19/12/2026 13:48–13:49

| Cenário | F20 ms | F25 ms | Tempo | F20 KiB | F25 KiB |
|---|---:|---:|---:|---:|---:|
| statistics.mean de lista | 15,689 | 9,178 | -41,5% | 7096 | 6568 |
| min/max de lista e intervalo | 75,808 | 10,458 | -86,2% | 10340 | 6524 |
| parallel for de 100.000 itens | 14,908 | 8,617 | -42,2% | 11284 | 3472 |
| re.search repetido | 66,081 | 2,416 | -96,3% | 4216 | 4144 |
| statistics.median de lista | 22,641 | 7,345 | -67,6% | 5724 | 5784 |
| statistics.fmean de range | 13,141 | 8,409 | -36,0% | 4060 | 3304 |
| math.fsum de range | 11,055 | 7,479 | -32,3% | 3980 | 3292 |
| statistics.median de range | 7,132 | 1,369 | -80,8% | 4072 | 3328 |
| re.findall repetido | 26,982 | 2,505 | -90,7% | 4312 | 4276 |
| statistics.pvariance | 7,470 | 7,544 | +1,0% | 3628 | 3744 |
| csv.loads de 501 linhas | 7,386 | 6,540 | -11,5% | 4184 | 4196 |
| json.loads | 2,777 | 2,855 | +2,8% | 3356 | 3460 |
| csv.loads de 2 linhas | 10,546 | 10,520 | -0,2% | 3408 | 3488 |

[Amostras de tempo e memória](stdlib.json). A passagem por listas e os intervalos foram medidos separadamente. A economia de pico observada no laço paralelo foi de 69,2%. JSON e variância ficaram ligeiramente mais lentos. A mediana da lista usou 60 KiB a mais. O CSV pequeno ficou praticamente estável. São medições da máquina local, sem garantia de ganho para todos os programas.

### Suíte geral · 19/12/2026 13:49

101 rodadas por cenário, verificando saída idêntica das duas versões e do CPython 3.12.16. O limite do projeto é 5% de aumento na mediana de cada cenário em relação à F20.

| Cenário | F20 ms | F25 ms | CPython ms | Variação F25 sobre F20 |
|---|---:|---:|---:|---:|
| Aritmética | 5,170 | 5,242 | 17,452 | +1,4% |
| Chamadas | 6,832 | 6,729 | 21,084 | -1,5% |
| Coleções | 9,449 | 9,406 | 25,064 | -0,5% |
| Dicionários | 5,123 | 4,415 | 16,840 | -13,8% |
| Objetos | 12,697 | 11,818 | 16,245 | -6,9% |
| Inicialização | 1,261 | 1,256 | 10,318 | -0,4% |

[Amostras gerais e saída de cada programa](timing.json). Os seis cenários passaram. Os tempos com Python incluem o início de um processo. Não representam uma comparação geral de linguagens. A revisão do perfil de release aplica codegen-units = 1 apenas ao pacote astra-vm. O limite de regressão não mudou.

### Validação final · 19/12/2026 13:49:23–13:49:46

| Horário de Brasília | Configuração | Resultado |
|---|---|---|
| 13:49:23–13:49:39 | Linux x64, Rust 1.100.1, debug e release | 625 testes aprovados em cada configuração, 0 falhas. Formatação, Clippy, 3 testes do benchmark e exemplos aprovados |
| 13:49:39–13:49:45 | Linux x64, Rust 1.74.0, debug | 625 aprovados e 0 falhas |
| 13:49:45–13:49:46 | Windows GNU x64 e macOS ARM64 | cargo check aprovado nos dois alvos. Sem execução nativa |
| 13:49:46 | Comparação binária com cmp | O executável release validado é idêntico ao medido na última série |

A suíte passou de 606 para 625 testes únicos, com [19 casos novos](../../crates/cli/tests/f21_25.rs). A revisão foi local. CI, revisão independente, testes nativos dos instaladores em Windows e macOS, assinatura e notarização continuam pendentes. As medidas da última série são as referências para esta candidata. As séries anteriores registram problemas e hipóteses descartadas, sem compor as medianas finais.
