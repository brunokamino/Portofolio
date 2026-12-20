# Registradores, AstraNum e JIT experimental

[Comparativo anterior](RUST_NATIVE.md) · [Dados brutos](registers.json) · [Execução completa](https://github.com/brunokamino/Portofolio/actions/runs/50672042116)

## Diário de 20/12/2026 · horário de Brasília

- 16h46 · Tradução de expressões inteiras para registradores e primeiro ensaio do Cranelift. O cálculo e a rejeição de estouro passaram. Corrigido o escape de `%` no gerador do exemplo inválido. [Repetição aprovada](https://github.com/brunokamino/Portofolio/actions/runs/50671719470).
- 16h48 · [Primeira medição](https://github.com/brunokamino/Portofolio/actions/runs/50671719416) de chamadas e vetores. Em 10 milhões de operações, função de três argumentos de 1.867,55 para 742,31 ms e soma em blocos de 239,27 para 12,94 ms. Objetos de um campo passaram de 600,39 para 606,32 ms. Conferidas as instruções SIMD `addpd`, `subpd` e `mulpd` na rotina de float64 no Linux x64.
- 16h50 · [Comparação isolada](https://github.com/brunokamino/Portofolio/actions/runs/50671871919) com o JIT e variação do número de classes. Testes para a limpeza e reutilização de memória, tratamento de caudas e números não finitos.
- 16h51 · Cache de posições para objetos com dois a quatro atributos e repetição completa com objetos de três campos. O ensaio anterior usa objetos de um campo. Os processadores podem mudar entre execuções, portanto cada tabela compara executáveis do mesmo ensaio.

## Escopo da alteração

- **Funções.** A VM transforma expressões puras curtas com dois a quatro argumentos inteiros em planos de até 20 registradores. Operadores cobertos são `+`, `-`, `*` e resto não negativo por divisor positivo. Tipos diferentes, anotações, argumentos padrão, efeitos, estouro e operações incompatíveis seguem o caminho convencional. O retorno rápido preserva a contagem de instruções. A VM geral continua baseada em pilha.
- **Objetos.** Quatro classes ficam no cache de métodos por chave. Após a quarta, a última entrada é substituível. Nas leituras e atualizações de métodos especializados, um cache de 32 posições guarda apenas índices no objeto pequeno e confere a chave real a cada acesso. Propriedades e campos de instância mantêm precedência.
- **AstraNum.** Buffers int64 e float64 já existiam. Soma, subtração e produto elemento a elemento de dois buffers contíguos do mesmo tipo e dimensões agora acessam fatias diretamente. O compilador pode vetorizar os laços de float64. Soma total mantém a ordem sequencial. Matrizes transpostas, promoção e broadcasting preservam o caminho genérico.
- **Memória.** A coleta pode reter um único buffer numérico de até 512 KiB por heap. Somente mesmo tipo e comprimento são reutilizados. A reserva volta a cobrar passos e limite de bytes e zera os elementos. O contador de bytes vivos não inclui o buffer livre. Reutilização validada pela identidade do endereço em teste unitário. Não foi medida redução de RSS.
- **JIT.** O [laboratório Cranelift](../experiments/jit/src/main.rs) é independente da CLI. Recebe uma definição de função, verifica o bytecode e compila o plano para uma função nativa com soma, subtração e multiplicação verificadas. O laço externo está em Rust e passa os argumentos `i, 3, 7, 1` conforme a aridade. Não executa o corpo do módulo. Esse resultado não representa um JIT geral da linguagem.

## Como interpretar os tempos

Base fixa [PR #22 antes desta rodada](https://github.com/brunokamino/Portofolio/commit/5659c79b095d4f3c8c4c44ed9499fde199d16861). [Candidata medida](https://github.com/brunokamino/Portofolio/commit/5bf2c52144b2351df4fe19b10c236873dcd3dbce). Mesmas entradas e operações em cada caso, com tipos próprios de cada linguagem. A mediana é do processo inteiro, inclusive inicialização, após um aquecimento. As ordens de execução alternam a cada rodada. Rust nativo usa otimização e verificação de estouro. O compilador pode eliminar chamadas e simplificar laços. A compilação prévia dos executáveis está fora da medição.

Os cinco programas anteriores são mantidos. A nova função calcula `x * y + z` com três argumentos. O caso vetorial soma um vetor de 1.000 valores iguais a 1,0 a outro inicialmente zerado, com nova saída por soma. Dez milhões de operações correspondem a 10 mil passagens sobre mil elementos. A referência desse caso é a soma exata esperada. Nos demais testes, um processo CPython fornece a referência. Conferimos a saída a cada execução. Ganho é o tempo da base dividido pelo tempo da candidata. Menos de 1 indica piora.

## Medianas em milissegundos · Linux x64, AMD EPYC 7763, Rust 1.100.1

Foram 378 medições na tabela principal, 54 no comparativo com JIT e 100 com classes. As três tabelas somam 532 medições, sem contar aquecimentos. Os 701 testes de release passaram. No ensaio de 10 milhões, a soma em blocos levou 95,1% menos tempo e a função com três parâmetros, 61,1% menos. Os cinco programas anteriores oscilaram menos de 1%, sem evidência de ganho geral. A lista dinâmica não é o vetor denso da AstraNum.

| Programa | Operações | PR anterior | Nova VM | Rust | Ganho | Nova VM / Rust |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Aritmética | 1 mi | 9,747 | 9,786 | 1,927 | 1,00× | 5,08× |
| Acumulador local | 1 mi | 12,933 | 12,868 | 2,108 | 1,01× | 6,10× |
| Listas | 1 mi | 69,550 | 69,558 | 2,455 | 1,00× | 28,34× |
| Funções | 1 mi | 42,015 | 42,029 | 1,376 | 1,00× | 30,55× |
| Objetos | 1 mi | 70,966 | 71,202 | 1,848 | 1,00× | 38,53× |
| Função com três argumentos | 1 mi | 218,837 | 85,807 | 1,713 | 2,55× | 50,10× |
| Soma vetorial | 1 mi | 29,266 | 3,504 | 1,084 | 8,35× | 3,23× |
| Aritmética | 10 mi | 96,653 | 96,045 | 12,074 | 1,01× | 7,95× |
| Acumulador local | 10 mi | 120,270 | 120,570 | 13,710 | 1,00× | 8,79× |
| Listas | 10 mi | 681,725 | 679,848 | 16,018 | 1,00× | 42,44× |
| Funções | 10 mi | 407,061 | 406,799 | 5,817 | 1,00× | 69,93× |
| Objetos | 10 mi | 697,727 | 701,704 | 10,562 | 0,99× | 66,44× |
| Função com três argumentos | 10 mi | 2168,376 | 842,663 | 7,489 | 2,57× | 112,52× |
| Soma vetorial | 10 mi | 270,188 | 13,136 | 3,238 | 20,57× | 4,06× |

### JIT isolado · nove rodadas

A segunda medição de `mix(i, 3, 7)` inclui o custo de compilação do JIT. O laboratório e o Rust usam um laço nativo, enquanto a VM também interpreta o laço. O tempo não pode ser atribuído exclusivamente ao compilador. As três saídas foram idênticas. Os tempos de Rust e da VM podem variar na repetição.

| Chamadas | Nova VM | Rust | JIT | VM / JIT |
| --- | ---: | ---: | ---: | ---: |
| 1 mi | 85,403 | 1,385 | 3,745 | 22,80× |
| 10 mi | 841,685 | 5,851 | 26,473 | 31,79× |

### Um milhão de chamadas em objetos com três campos · dez rodadas

| Classes alternadas | PR anterior | Nova VM | Ganho |
| --- | ---: | ---: | ---: |
| 1 | 143,960 | 144,523 | 1,00× |
| 2 | 143,738 | 144,746 | 0,99× |
| 3 | 146,033 | 145,126 | 1,01× |
| 4 | 171,282 | 145,334 | 1,18× |
| 5 | 172,792 | 166,644 | 1,04× |

O tempo caiu 15,1% com quatro classes. Com uma ou duas, o aumento ficou abaixo de 1%. O teste altera simultaneamente o cache de métodos e o de posições, por isso não isola a contribuição de cada um.

## Reprodução

Use Linux x64 com Rust estável recente para o laboratório (o ambiente medido usou 1.100.1). A CLI padrão preserva seu manifesto e arquivo de dependências. O laboratório tem um workspace e um Cargo.lock separados. Em Astra-Lang, após o checkout da alteração, execute os comandos a seguir.

```sh
base=$(mktemp -d)
git worktree add --detach "$base/reference" 5659c79b095d4f3c8c4c44ed9499fde199d16861
cargo build --release --locked -p astra --manifest-path "$base/reference/Astra-Lang/Cargo.toml" --target-dir "$base/build"
cargo build --release --locked -p astra --target-dir target
cargo test --workspace --locked --release
python3 tools/native_bench.py "$base/build/release/astra" target/release/astra --runs 9 --sizes 1000000 10000000
cargo build --release --locked --manifest-path experiments/jit/Cargo.toml --target-dir experiments/jit/target
rustc --edition=2021 -O -C overflow-checks=yes benchmarks/native.rs -o target/native
python3 tools/register_bench.py "$base/build/release/astra" target/release/astra target/native experiments/jit/target/release/astra-jit-lab
git worktree remove "$base/reference"
```

Para rodar o laboratório isolado, salve em `mix.astra` somente a definição abaixo. O segundo argumento do executável controla as iterações, entre 1 e 100 milhões.

```python
def mix(x, y, z):
    return x * y + z
```

```sh
experiments/jit/target/release/astra-jit-lab mix.astra 10000000
```

Saída esperada em stdout — `150000055000000`. A duração da compilação é registrada em stderr. O laço externo e a soma são implementados pelo laboratório. Use apenas funções confiáveis no experimento. Para promover o JIT à CLI ainda faltam integração ao controle de passos, limites de compilação, suporte a outras plataformas e retorno transparente ao interpretador.
