# Como a Astra executa um programa

[Início](../README.md) · [Manual](GUIA_PT_BR.md) · [Objetos e dados](OBJETOS32.md) · [Ferramentas](TOOLS.md)

A Astra 0.12.0-dev separa a implementação em seis pacotes Rust, chamados *crates*. Cargo compila esses componentes em um executável nativo. Quando você abre um arquivo `.astra`, esse executável compila **o seu programa** em bytecode e o executa na máquina virtual. O Python é opcional para chamar o executável e também é usado nas ferramentas de desenvolvimento.

## Da versão 0.1 à 0.12

A [primeira implementação em Rust](https://github.com/brunokamino/Portofolio/tree/37a9c04e43beb5030c5629d54d0fc03553c75349/Astra-Lang) já separava a leitura do código da execução. A ideia era poder mudar a sintaxe sem ensinar a VM a ler texto e otimizar a execução sem reescrever o parser. A primeira versão tinha cinco pacotes. A biblioteca padrão ganhou um pacote próprio na 0.6.

### Um exemplo que as duas versões entendem

```python
total = 2 + 3 * 4
print(total)
```

O lexer entrega uma sequência de tokens. O parser decide quais partes pertencem a cada operação. Na árvore abaixo, a multiplicação fica dentro da soma. A VM pode calcular o produto antes de somar o 2.

```mermaid
flowchart TD
    A["Atribuição"] --> N["Nome · total"]
    A --> S["Soma"]
    S --> X["2"]
    S --> M["Multiplicação"]
    M --> Y["3"]
    M --> Z["4"]
```

Na VM inicial, o ponteiro `ip` avançava pela sequência de instruções. Uma operação binária retirava dois valores e devolvia o resultado à pilha. A tabela mostra a execução conceitual da expressão, com o topo à direita. O compilador atual pode antecipar cálculos constantes e emitir menos instruções.

| Passo | Pilha depois da operação | Variável global |
| --- | --- | --- |
| Carregar os três números | `[2, 3, 4]` | Ainda sem valor |
| Multiplicar 3 por 4 | `[2, 12]` | Ainda sem valor |
| Somar 2 e 12 | `[14]` | Ainda sem valor |
| Guardar o resultado | `[]` | `total = 14` |
| Ler a variável e imprimir | `[]` | `total = 14` |

### O que mudou no código Rust

| Etapa | 0.1 Foundation | 0.12 em desenvolvimento |
| --- | --- | --- |
| Lexer | [`lex`](https://github.com/brunokamino/Portofolio/blob/37a9c04e43beb5030c5629d54d0fc03553c75349/Astra-Lang/crates/syntax/src/lexer.rs) percorria linhas, criava um vetor de caracteres por linha e mantinha uma pilha de níveis. Entrar num bloco emitia `Indent`, sair emitia `Dedent`. | [`scan`](../crates/syntax/src/lexer.rs) reutiliza o vetor, acompanha delimitadores abertos e continua expressões em várias linhas. O console consulta `needs_more_input` para decidir quando executar. |
| Parser | [`suite` e `expression`](https://github.com/brunokamino/Portofolio/blob/37a9c04e43beb5030c5629d54d0fc03553c75349/Astra-Lang/crates/syntax/src/parser.rs) separavam blocos e expressões. O parser manual no estilo Pratt usava a precedência mínima para agrupar operadores. | O [parser](../crates/syntax/src/parser.rs) mantém essa estratégia e reconhece assinaturas, tipos, classes e exceções. Controla profundidade dos blocos e das expressões e conta nós para recusar entradas excessivas. |
| VM | [`run`](https://github.com/brunokamino/Portofolio/blob/37a9c04e43beb5030c5629d54d0fc03553c75349/Astra-Lang/crates/vm/src/lib.rs) lia instruções com `match`, atualizava a pilha, acessava variáveis globais e conferia saltos. Já permitia limitar os passos. | A [VM](../crates/vm/src/lib.rs) mantém quadros de chamada, reaproveita armazenamento de variáveis locais, coleta objetos e especializa operações frequentes. O cache de métodos reduz buscas repetidas. |

### Como a execução cresceu

```mermaid
flowchart TD
    A["0.1 · pilha e globais"] --> B["0.2 e 0.3 · chamadas e iteração"]
    B --> C["0.4 · coleções e coleta de lixo"]
    C --> D["0.5 · módulos e classes"]
    D --> E["0.6 · biblioteca em Rust"]
    D --> F["Verificação e imagens ASTC"]
    E --> G["0.9 a 0.12 · execução especializada"]
    F --> G
    G --> H["Objetos e consultas SQLite"]
    G --> I["AstraNum e operações vetoriais"]
```

Para acompanhar os marcos em detalhe, veja o [registro de versões](../CHANGELOG.md). Os dois caminhos do diagrama representam áreas de desenvolvimento que coexistem na VM.

## Acompanhe uma execução

Na raiz de `Astra-Lang`, use o mesmo arquivo para verificar, inspecionar e executar o código.

```sh
cargo run --locked -p astra -- check examples/total.astra
cargo run --locked -p astra -- disassemble examples/total.astra
cargo run --locked -p astra -- run examples/total.astra --stats
```

O primeiro comando verifica o programa sem executá-lo. O segundo mostra as instruções reais desta versão. O terceiro imprime `250.0` e envia as estatísticas para a saída de diagnóstico.

```python
import math

pagamentos = [150, None, 0]
total = [x ?? 100 for x in pagamentos] |> math.fsum
print(total)
```

1. **Leitura e análise léxica.** A CLI abre o arquivo. O lexer identifica nomes como `pagamentos`, literais como `150` e operadores como `??`. Ele preserva posições para indicar onde ocorreu um erro e representa mudanças de indentação com tokens próprios.
2. **Análise sintática.** O parser usa precedência de operadores para montar uma árvore de sintaxe abstrata (AST). No exemplo, a substituição por `100` acontece dentro da compreensão de lista. O operador `|>` recebe a lista inteira.
3. **Compilação.** O compilador resolve os nomes, reserva posições para variáveis e emite instruções, constantes e saltos. A posição no fonte acompanha as instruções para facilitar o diagnóstico.
4. **Verificação.** Antes da execução, o verificador confere operandos, destinos dos saltos e altura da pilha nos pontos em que caminhos se encontram. A mesma etapa protege o carregamento de imagens ASTC contra estruturas inválidas.
5. **Execução.** A VM mantém uma pilha de valores e um quadro por chamada, com variáveis locais e a posição da próxima instrução. Ao percorrer a lista, preserva `150`, troca `None` por `100` e preserva `0`. A função nativa `math.fsum` soma os três valores e `print` mostra o resultado.

## Onde alterar cada parte

| Pacote Rust | Responsabilidade | Exemplo de alteração |
| --- | --- | --- |
| [syntax](../crates/syntax/) | Lexer, parser e AST | Reconhecer um novo operador e definir sua precedência |
| [compiler](../crates/compiler/) | Resolução de nomes e geração de instruções | Traduzir uma expressão da AST para bytecode |
| [bytecode](../crates/bytecode/) | Programa, instruções, formato e verificação | Definir operandos e validar referências |
| [vm](../crates/vm/) | Execução, chamadas e memória | Implementar o efeito de uma instrução na pilha |
| [stdlib](../crates/stdlib/) | Bibliotecas nativas | Adicionar uma função numérica em Rust |
| [cli](../crates/cli/) | Comandos, arquivos e integração | Expor um comando e testar a execução completa |

## Memória e compatibilidade

Listas, dicionários e instâncias podem compartilhar referências no heap da VM. Se duas variáveis apontam para a mesma lista, uma alteração feita por uma delas aparece na outra. O coletor rastreia os objetos alcançáveis a partir das raízes da execução. Consulte as métricas de `--stats` ao investigar alocações.

O formato ASTC permite salvar o programa compilado. A revisão integrada em #14 emite **ASTC 9** e aceita versões de 1 a 9. Uma VM antiga pode desconhecer instruções ou funções recentes. Para distribuir um programa, use o compilador e a VM da mesma revisão e teste os caminhos que dependem de arquivos, banco ou rede com as [permissões necessárias](NATIVAS.md).

## Decisões de implementação por etapa

As notas técnicas abaixo registram o estado do projeto em cada fase desde a 0.8. Os números de formato e recursos planejados nessas notas pertencem às respectivas revisões. Para a versão atual, consulte o [histórico](../CHANGELOG.md).

## Runtime conventions

Each expression leaves one value on the stack. StoreGlobal, Print and Pop consume their values. Statements leave the stack balanced. Conditional jumps only inspect the top value; both paths explicitly remove it where required. Short-circuit logical operators retain the original operand when they skip the right expression.

The VM checks jumps and operand availability at runtime. F1 adds a control-flow stack-height verifier and operand validation before execution, including unreachable instruction operands and invalid fallthrough. The ASTC loader verifies decoded bytecode. Class and module metadata and attribute operands are verified before VM execution.

## Planned boundaries

| Component | Plan |
| --- | --- |
| Semantic analyzer | Resolve locals, lexical scopes and validate declarations |
| Function runtime | Call frames, arguments, returns, closures |
| Bytecode codec | Versioned magic header, portable opcodes, limits and validation before execution |
| Optimizer | Constant folding that preserves errors, dead code and peephole optimizations |
| Runtime object model | Collections, modules, instances, functions, exceptions |
| Memory manager | Extend the existing heap/mark-sweep roots for new object types, profile memory and introduce resource limits |
| Standard library | IO, math, strings, collections, path and time APIs |
| Module loader | Deterministic resolution, imports and module caching |
| Package manager | Manifest, lockfile, registry format and reproducible resolution |
| FFI | Deliberate native ABI, unsafe boundary and ownership specification |
| Concurrency | Design thread/task semantics and GC synchronization; do not assume absence of global locks |
| JIT | Investigate only after interpreter profiling and verified semantics |
| Developer tools | Multiline REPL, formatter, debugger, LSP and editor syntax |
| Testing | Golden tests, fuzzing for parsers, malformed bytecode verification and benchmarks |

## Roadmap

1. Foundation: lexer/parser, AST, bytecode compiler and a stack VM with basic control flow.
2. Execution model: lexical scopes, user functions and stack frames; add for/range and returns.
3. Objects: lists, dictionaries, strings, modules, object model and memory management.
4. Tooling: diagnostics, formatters, multiline REPL and a validated binary format (.astc).
5. Optimization: profiling, benchmark baselines, compact opcodes, constant folding, cached lookups and instruction specialization.
6. Ecosystem: package management, FFI, LSP, standard library, and exploration of concurrency/JIT.

Performance gates: compare semantically equivalent programs with a pinned CPython version, the same inputs, release builds and reported hardware. Measure wall time, allocations and memory for arithmetic loops, function calls, collections and startup independently. Publish results including regressions and limitations.

## Function runtime (F2)

Each function has a separate instruction chunk, arity and ordered local slots. The module creates function references from the global constants table. The compiler reserves the function name globally before compiling and resolves assigned names/parameters to local slots.
A call consumes callee + arguments from the caller operand stack, then pushes a frame with its own instruction pointer, local slots and stack base. Return consumes exactly one operand and restores the caller with the returned value. The bytecode verifier analyzes each chunk in isolation; calls have a known stack effect and function-only opcodes are rejected in the module. Call depth is bounded.

## Iteration runtime (F3)

Ranges are immutable triples; a range iterator keeps its own next index and advances with checked arithmetic. GetIter consumes a range and produces an internal iterator. IterNext keeps the iterator on the stack and pushes a value-or-None and a boolean, so both outcomes have the same stack effect. F8 emits ForLocal or ForGlobal to advance and bind in one instruction. The legacy IterNext remains supported for earlier ASTC images. DropBelowTop preserves a return value while removing active iterators before Return. The verifier validates operand counts while the VM checks dynamic value types.

## Heap and collections (F4)

The VM heap uses stable numeric handles identifying tagged list and dictionary objects. Lists store vectors of values; dictionaries combine ordered key/value entries with a hash index. References may form cycles without using cyclic Rust Rc ownership. The object arena owns each object once; F4.1 adds early reclamation with slot reuse.
Runtime-aware formatting, structural equality, truthiness and indexing resolve handles through the heap. Equality uses an iterative pair worklist and a visited set; rendering detects cycles and caps nesting depth. These decisions enable the mark/sweep collector; roots include globals, call-frame locals, operand stacks and iterators.

## Garbage collection and stats (F4.1)

A non-moving mark/sweep collector runs between instructions, after a configurable allocation threshold (default 256; grows with live-set size). It traverses the root graph iteratively, including references embedded in active list/dict iterators. It sweeps unreachable slots into a free list, reuses slots on subsequent allocations and tracks allocations, collections, reclaimed objects, live/peak objects and arena slots. Heap references cannot appear in bytecode constants, so the root set covers the runtime values.
This draft collector does not collect Rust strings individually, compact arena capacity, enforce a memory ceiling, or support finalizers/weak refs. Its correctness depends on extending root discovery when closures or modules are introduced.

## Modules and classes (F5.1–F5.2)

The CLI discovers local imports recursively, parses each sibling module and passes a deterministic module map to the compiler. Its initializer is emitted into a separate zero-argument function chunk; symbols are allocated as qualified global slots. ImportModule executes the initializer on its first use and caches the module object; re-entrant initialization is rejected. Export metadata maps public names to global slots.

Classes use immutable metadata with method function IDs. Instances hold a class ID and dynamic field map in the existing heap. GetAttr resolves fields or methods, producing a bound method when needed; StoreAttr writes an instance field. Constructors and module initialization use distinguished frame return continuations to deliver an instance or module instead of the raw return value. The GC roots include bound-method receivers and pending constructor instances, and instance fields are traced even through cycles. The verifier checks class/method references, module initializer/export references, attribute name constants and the stack effects of the new instructions.

## Measured VM optimization checkpoint (F5.P)

Frames now recycle bounded, cleared local-slot vectors (at most 32 retained vectors, each capacity at most 1024); arguments move directly from the operand stack into the local slots without an intermediary allocation. Recycled slots contain no values and therefore are not GC roots. Integer Add/Sub/Mul use checked in-place operations when both operand tags are integers; dynamic and overflow behavior remain unchanged. The bytecode API and verifier stack effects remain identical. See PERFORMANCE.md for timing evidence and the native measurement gate.

## Native standard library (F5.3a)

An immutable NativeModule/NativeFunction registry lives with bytecode metadata.
Compiler imports native names as constant module values; local sibling loading
skips those names. Existing GetAttr resolves native exports; Call dispatches via
Builtin::Native. Thus no new opcodes, jumps or stack effects are required.
The astra-stdlib crate implements pure numerical, random/time state and JSON
operations; VM-owned collections are accessed only through the native bridge. State
is per VM, clocks initialize lazily; native sequence and JSON operations are bounded,
debit estimated work from the step budget and cannot run GC mid-instruction.
The standard-library registry extends the Value/Builtin representation, so native
benchmarks must be repeated before claims about 0.6 performance. File and desktop access require separate opt-ins.

## F6 native program images

`astra build file.astra` writes file.astc with embedded module bytecode. The first
eight bytes are ASTC, version byte 5 (versions 1 through 4 remain readable) and three reserved zero bytes. A little-endian
u32 payload length precedes tagged UTF-8 JSON. Decoding enforces an 8 MiB image
cap, checks version, length, operands, stack states and handler joins. Heap
handles cannot be imported as constants. Use run, check or disassemble on the image.
Treat compiled programs as executable code. Validation does not provide a sandbox.
The optional --max-objects limit checks live arena objects after GC at instruction
boundaries. It does not cap bytes or transient allocations. Combine with --max-steps.

## F10–F12 execution changes

Constant folding uses checked integer arithmetic. A failed fold leaves the
runtime diagnostic intact. A reachability walk remaps function jumps after
local name analysis. Module code retains stable offsets for the REPL.

Captured environments and native bound receivers are traced heap objects.
A generator owns either a suspended frame, a running marker or an exhausted
marker. A suspended frame includes locals, the operand stack and relative
exception handler offsets. During iteration the caller keeps the generator
rooted while the VM restores its frame. Yield saves the frame again and
binds the caller's target. Recursive resumption is rejected.

## F13.1 logical lines and expressions

The lexer tracks expected closing delimiters with source spans. Physical
line breaks inside delimiters and after continuation operators do not emit
indentation changes. The REPL uses the same scanner for incomplete input.
The parser expands a vars group into ordinary assignments, retaining the
location of each name. A pipeline emits its input before the callee, then
Rotate2 and the usual Call or CallKw. Coalescing uses a conditional jump
after comparison with None. Both expressions use verified ASTC v2 instructions.

## 0.9

ASTC 3 adds unpack, recovery and parallel execution instructions. Parent indices must precede their children. The on-disk program is immutable during specialization. After warm-up, guarded runs of up to 512 operations can use a local accumulator and cached dictionary slots. The normal dispatcher handles misses. See [measurements](REVISAO_09.md).

## 0.10

ASTC 4 stores class method IDs separately from static method IDs. Older images default to an empty class method list. A bound class method captures a class ID and a function ID. Neither is a heap reference. Method lookup starts at the lexical parent for super calls, with the dynamic class passed to a class method. Instance fields always take precedence over cached methods.

Field keys use the first matching string constant in the append-only program. The first field lives inside the arena slot. Two through four fields use a vector and the fifth promotes the instance to a hash map. All representations trace their values during collection. See [F15](F15.md).

## 0.12

ASTC 5 adds CheckType, method signature annotations, interface IDs and property accessors. The verifier validates contract references, parameter names and arity, annotations and accessor shapes before dispatch. Getter and setter frames use the VM call limit and the regular collector roots. Names that could refer to accessors or required methods fall back to ordinary dispatch on writes. Private names use the lexical class index, which stays stable in append-only sessions.
