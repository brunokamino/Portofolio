# Revisão da Astra F26–F27 e ensaio de matrizes

19/12/2026, horário de Brasília (UTC−3). Linux x86-64, AMD EPYC 9V74, ambiente compartilhado. Build release com Rust 1.100.1. As medições variam com a carga do host. Consulte os dados brutos antes de extrapolar.

## Decisão técnica

Recomendo manter a aritmética escalar e criar uma camada numérica com armazenamento homogêneo. A prioridade é eliminar a lista temporária de cada produto interno. Em 256×256, o vetor atual reduz o tempo de cálculo de 1.726 para 1.190 ms comparado ao laço com B transposta. O preço é uma lista extra para cada uma das 65.536 células, 85 coletas adicionais e aproximadamente 7,6 MiB a mais no pico do processo.

## Diário

| Hora local | Alteração ou revisão |
|---|---|
| 14h18–14h21 | F26. Investigação do [CI anterior](https://github.com/brunokamino/Portofolio/actions/runs/50513463234). Os logs indisponíveis impediram atribuir causa. A regeneração local dos 150 casos de referência não mudou o arquivo. Conferência dos exemplos e do guia. |
| 14h22–14h24 | F27. Lexer, parser, AST, compilador, verificador, VM, formato ASTC 7 e casos positivos e negativos. A primeira mudança de divisão alterou attempt/fallback. O teste antigo detectou o problema e a correção preserva seu escopo. |
| 14h25 | O teste de entradas aninhadas detectou estouro da pilha em debug. Extração dos parsers de if e try e separação do processamento de operadores. O teste passou sem elevar o limite da pilha. |
| 14h25–14h27 | Perfil inicial de objetos e especialização de métodos. Uma variante que inspecionava todo carregamento regrediu 9,6% em dicionários. A verificação passou ao caminho de instâncias. |
| 14h28–14h29 | Repetição dos seis cenários gerais e dos sete de objetos. Primeiro ensaio matricial em cinco rodadas, com validação completa. |
| 14h30–14h31 | Teste final de matrizes com transposição de controle e cronômetro interno, seis rodadas. Revisão do guia, testes nativos Linux e verificação cruzada. Inclusão da matriz de CI. |
| 14h32 | Revisão dos resultados, dos limites de memória e da proposta de biblioteca numérica. |

## Matriz quadrada de float64

O [programa de teste](../../tools/stress/matrix.py) usa entradas determinísticas com valores inteiros exatamente representáveis em float64. A cada tamanho, uma execução adicional compara todas as células com o cálculo escalar em CPython 3.15.3. As seis execuções cronometradas alternam a ordem, cada uma em processo novo, e verificam as somas de todas as linhas. Nenhuma divergência. A versão vetorial gera B diretamente transposta, tal como o controle escalar transposto. A versão convencional acessa B por coluna. O controle também guarda a linha em variável local, portanto combina localidade e redução de indexações.

Medianas em milissegundos do cálculo isolado. As três primeiras colunas numéricas excluem a criação dos dados e o início do processo, assim como a contagem interna dos demais programas. A última coluna inclui inicialização, importações, cálculo, somas e saída. O RSS é a mediana dos picos de memória residente do processo inteiro.

| Implementação | 64² | 128² | 256² | RSS 256² em MiB | Total 256² em ms |
|---|---:|---:|---:|---:|---:|
| Astra escalar | 39,214 | 313,500 | 2.760,896 | 10,93 | 2.811,70 |
| Astra escalar com B transposta | 27,759 | 206,723 | 1.726,238 | 10,94 | 1.785,54 |
| Astra sum(row .* b[j]) | 14,420 | 115,155 | 1.189,972 | 18,52 | 1.242,05 |
| CPython 3.15.3 escalar | 29,893 | 223,873 | 2.027,956 | 16,44 | 2.099,06 |
| NumPy 2.3.5 em CPython 3.12.16 | 0,015 | 0,238 | 1,850 | 23,48 | 95,20 |
| Rust isolado com buffers f64 | 0,042 | 0,403 | 3,318 | 2,53 | 5,60 |

O NumPy disponível usa outro interpretador. O teste solicita uma thread às bibliotecas numéricas. O [protótipo Rust](../../tools/stress/dense.rs) usa três buffers contíguos e ordem i-k-j, com 1,5 MiB de dados em 256². Ainda não inclui conversões da VM, validação de finitude, orçamentos ou APIs públicas. O tempo nativo mede viabilidade, sem prometer o mesmo resultado após integração. O tamanho reduzido de alguns ensaios torna diferenças de microssegundos especialmente sensíveis a ruído.

### Alocações e CPU

| Astra | Objetos alocados na VM | Coletas | Pico de objetos vivos | CPU do processo em ms |
|---|---:|---:|---:|---:|
| Escalar 64² | 387 | 1 | 261 | 46,42 |
| Vetorial 64² | 4.483 | 17 | 452 | 18,30 |
| Escalar 128² | 771 | 3 | 516 | 333,63 |
| Vetorial 128² | 17.155 | 45 | 776 | 127,90 |
| Escalar 256² | 1.539 | 4 | 963 | 2.786,74 |
| Transposta 256² | 1.539 | 4 | 963 | 1.771,04 |
| Vetorial 256² | 67.075 | 89 | 1.544 | 1.233,13 |

Os contadores de --stats registram objetos gerenciados pela VM. Um vetor com milhares de valores pode contar como um único objeto. O [medidor Linux](../../tools/stress/measure.c) coleta RSS máximo, CPU de usuário e sistema somadas e faltas de página por processo com wait4. O maior pico vetorial das seis rodadas de 256² foi 18.988 KiB. O tempo total vetorial variou de 972 a 1.453 ms. Não houve medição de cada malloc, nem teste de vazamento de longa duração. [Amostras completas](matrix.json).

## Proposta de evolução numérica

1. Criar dot(a, b) experimental em Rust. A implementação atual de vector em crates/vm/src/heap/extras.rs copia cada Value, chama operations::binary e cria uma lista que Sum percorre novamente. Começar com listas emprestadas e um acumulador, preservando a ordem, i64 verificado, float finito, validação de dimensões e custo de passos. Critério inicial em 256² com B transposta — eliminar as 65.536 listas de produtos e testar se o tempo cai sem crescimento de RSS.
2. Criar um tipo de array com buffer f64 ou i64, dimensões, passos por eixo e deslocamento. Definir propriedade do buffer, regras de cópia e visualizações, inicialmente somente leitura. Cobrar bytes e trabalho antes de alocar, validar multiplicações de dimensões e integrar o buffer ao coletor. Um limite de objetos sozinho não controla o tamanho de cada buffer.
3. Implementar matmul(m×k, k×n) com saída reutilizável, percursos contíguos e blocos. Testar retangulares, dimensões vazias, dados irregulares, compartilhamento, overflow, limites de trabalho e resultados fracionários com tolerância definida. Comparar conversões e cálculo isoladamente.
4. Somente depois medir SIMD, BLAS opcional e paralelismo controlado. Declarar a política de arredondamento, promoção de tipos e valores não finitos antes de permitir mudanças de ordem nas somas. Adiar broadcasting geral até estabilizar formas, cópias e mutabilidade.

## Objetos

Medianas em ms de nove rodadas com um milhão de iterações, processo completo e saída idêntica. Uma rodada extra aquece cada caso. As cargas de leitura e escrita incluem o laço. [Amostras](objects.json).

| Operação | F25 | F27 | CPython 3.15.3 |
|---|---:|---:|---:|
| Construção | 171,43 | 89,55 | 118,00 |
| Leitura | 59,65 | 47,24 | 59,38 |
| Escrita | 36,06 | 36,62 | 47,03 |
| Getter | 134,41 | 68,15 | 79,74 |
| Método com soma | 160,69 | 79,28 | 114,79 |
| Atualização herdada | 255,28 | 94,93 | 144,81 |
| Caso original de objetos | 237,00 | 93,52 | 141,85 |

O caso original levou 60,5% menos tempo que na F25. A escrita isolada ficou 1,6% mais lenta. A [suíte geral](regression.json) com 51 rodadas passou no limite de 5% por cenário. A maior piora foi 4,2% em coleções. Resultados específicos destes programas, tamanhos e máquina.

## Reprodução

Compilar F25 e a candidata no mesmo host com cargo build --release --locked. Definir BASE para o executável F25 e PY315 para o CPython 3.15.3. O ensaio matricial usa Linux, cc, rustc e NumPy no Python que inicia o script.

~~~sh
python tools/release_check.py
cargo +1.74.0 test --locked --workspace
cargo check --locked --workspace --target x86_64-pc-windows-gnu
cargo check --locked --workspace --target aarch64-apple-darwin
python tools/benchmark.py --skip-build --baseline-exe "$BASE" --runs 51 --python-exe "$PY315" --json regression.json
python tools/benchmark_objects.py --python "$PY315" --baseline "$BASE" --json objects.json
python tools/stress/matrix.py --python "$PY315" --runs 6 --json matrix.json
~~~

No Linux, 633 testes passaram em debug e em release. Rust 1.74 passou nos 633 testes com dependências locais offline e diretório de build separado. Formatação, Clippy com avisos fatais, 25 exemplos compilados, 24 comparados em três modos, 21 trechos do guia verificados e 20 saídas conferidas. As duas verificações cruzadas passaram. A execução nativa no Windows e macOS e a validação gráfica continuam pendentes.
