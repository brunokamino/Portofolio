# Astra 0.12-dev e Rust nativo

[Benchmark no GitHub Actions](https://github.com/brunokamino/Portofolio/actions/runs/50670283260) · [Amostras em ms](native-stress.json) · [Comparação com CPython](BENCHMARKS.md)

## Diário de 20/12/2026 · Brasília (UTC−3)

- 16h26 · [Primeiro ensaio](https://github.com/brunokamino/Portofolio/actions/runs/50669446110). O agrupamento de reduções com inteiros e a atualização de listas diminuíram os tempos de aritmética e coleções. Com 10 milhões de iterações, chamadas passaram de 478,39 para 497,65 ms e objetos de 733,48 para 742,68 ms.
- 16h30 · Segunda rodada. A VM evita analisar repetidamente a mesma sequência incompatível em um lote. Chamadas simples com um argumento inteiro global podem usar diretamente o plano da função. No [segundo ensaio](https://github.com/brunokamino/Portofolio/actions/runs/50669846324), funções ganharam 1,35× com 10 milhões de iterações. Objetos ainda levaram 663,81 ms contra 644,33 ms da referência do mesmo executor.
- 16h34 · Terceiro ensaio. Os métodos simples de leitura e aritmética agora consultam o campo uma vez. A alteração usa uma referência mutável temporária somente para campos existentes após verificar as restrições de acesso. A escrita só acontece depois de confirmar o tipo e o resultado aritmético. Foram adicionados testes com um, três e nove campos.

A VM processa até 128 iterações por vez em reduções simples com um acumulador e até quatro operações com constantes. Valida os índices de variáveis, o salto de retorno e os operadores. Ao falhar uma verificação, preserva a iteração pendente para a execução normal. A atualização direta de listas exige o mesmo receptor e a mesma variável de índice. A contagem de passos continua disponível e a especialização permanece desativada quando há orçamento de instruções.

## Tempos de processo

A referência é a [main após o PR #21](https://github.com/brunokamino/Portofolio/commit/1bac3e43547e7ee283c8967aaf188282c50a87da). A [candidata medida](https://github.com/brunokamino/Portofolio/commit/929ea82fc6e85d18f0e94825769fabbd6c966624) é a versão de código usada na última rodada. A coluna “Ganho” divide o tempo anterior pelo novo. Valores abaixo de 1 indicam regressão. A última coluna indica quantas vezes a Astra otimizada demorou em relação ao Rust nativo.

Linux x64, AMD EPYC 7763, Rust 1.100.1. Cada coluna de tempo está em milissegundos.

| Caso | Iterações | Astra anterior | Astra nova | Rust | Ganho | Nova / Rust |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Aritmética | 1 mi | 40,748 | 10,385 | 2,142 | 3,92× | 4,85× |
| Acumulador local | 1 mi | 52,829 | 12,623 | 1,975 | 4,19× | 6,39× |
| Listas | 1 mi | 84,504 | 69,548 | 2,482 | 1,22× | 28,02× |
| Funções | 1 mi | 57,883 | 42,080 | 1,377 | 1,38× | 30,56× |
| Objetos | 1 mi | 97,421 | 71,055 | 1,965 | 1,37× | 36,16× |
| Aritmética | 10 mi | 388,387 | 97,132 | 12,216 | 4,00× | 7,95× |
| Acumulador local | 10 mi | 517,165 | 120,712 | 12,276 | 4,28× | 9,83× |
| Listas | 10 mi | 834,765 | 682,133 | 16,048 | 1,22× | 42,51× |
| Funções | 10 mi | 566,165 | 408,138 | 5,875 | 1,39× | 69,46× |
| Objetos | 10 mi | 962,641 | 698,747 | 10,564 | 1,38× | 66,15× |

Na última rodada, as dez combinações de carga e tamanho melhoraram. Em 10 milhões de iterações, o acumulador local levou 76,7% menos tempo. O teste de objetos caiu de 962,64 para 698,75 ms, uma redução de 27,4%. Rust foi mais rápido em todos os casos. A diferença foi maior em funções, onde o compilador de Rust pode eliminar o custo da chamada. A próxima investigação deve separar o custo de despacho dos acessos a campos e da movimentação de valores na pilha.

O ensaio final teve 270 medições e 30 aquecimentos com saídas iguais às referências. O conjunto de testes de release passou em Linux (696 testes). O comparativo de tempo não abrange Windows ou macOS.

## Método

Cada linha traz a mediana de nove execuções após um aquecimento por executável. Alternamos a ordem dos três processos no mesmo executor Linux. O cronômetro inclui a inicialização, leitura e compilação da fonte pela Astra, execução e saída. A compilação de Rust e das duas VMs ocorre antes da medição. O programa Rust recebe o tamanho em tempo de execução, usa i64, otimização `-O` e verificação de estouro. O compilador nativo pode incorporar funções ou otimizar laços. A razão entre tempos descreve o programa inteiro.

O [medidor](../tools/native_bench.py) confronta a saída completa de cada execução com CPython e interrompe a medição ao detectar divergência. Em cada versão de Astra são executados os mesmos arquivos. A [referência nativa](../benchmarks/native.rs) usa as mesmas entradas, operadores aritméticos e ordem lógica. Os tipos internos são diferentes. Em Rust a lista é um array fixo e o objeto é um struct com despacho estático de método.

| Caso | Trabalho por iteração | Saída conferida |
| --- | --- | --- |
| Aritmética | Somar `(i % 97) * 3` | Total |
| Acumulador local | Subtrair `(i % 71) * 5 - 2` dentro de uma função em Astra | Total |
| Listas | Incrementar o elemento `i % 5` e somar o valor atualizado | Total e posições 0 e 4 |
| Funções | Somar o retorno de `calculate(i)`, que calcula `i * 3 + 7` | Total |
| Objetos | Somar o retorno de um método que incrementa um contador em `i % 5` | Total e valor final do campo |

O ensaio de estresse amplia o número de iterações, mantendo o conjunto de dados pequeno. Não mede pressão de memória, concorrência nem matrizes. As máquinas do CI são compartilhadas. Compare apenas as colunas de uma mesma rodada.

## Reprodução

Na pasta Astra-Lang em Linux, com Rust estável e Python 3.10 ou posterior, gere uma cópia isolada do executável de referência. O comando usa o commit anterior às otimizações.

```sh
base=$(mktemp -d)
git worktree add --detach "$base/reference" 1bac3e43547e7ee283c8967aaf188282c50a87da
cargo build --release --locked -p astra --manifest-path "$base/reference/Astra-Lang/Cargo.toml" --target-dir "$base/build"
cargo build --release --locked -p astra --target-dir target
python3 tools/native_bench.py "$base/build/release/astra" target/release/astra --runs 9 --sizes 1000000 10000000
cargo test --locked --release --workspace
git worktree remove "$base/reference"
```

O relatório local é gravado em `target/native.json`. O teste `range_fast` compara a VM especializada com a execução comum para laços, erros e chamadas, inclusive a contagem de instruções dos casos válidos.
