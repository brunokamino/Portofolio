# Astra Language

**Astra** é uma linguagem experimental de programação inspirada na legibilidade do Python, desenvolvida com compilador de bytecode e máquina virtual escritos em Rust.

Versão: **0.6.0 Development** (protótipo em validação). Astra não é um interpretador de arquivos Python nem depende de CPython. O desempenho da VM foi medido contra a versão anterior e referências em Rust; a comparação nativa contra Python ainda não foi medida.

## Quick start

Requisitos: Rust com Cargo (1.74 ou mais recente), terminal e Git. Não há dependências externas do Cargo nesta versão.

```bash
cd Astra-Lang
cargo build --workspace
cargo test --workspace
cargo run -p astra -- run examples/hello.astra
cargo run -p astra -- run examples/fibonacci.astra
cargo run -p astra -- run examples/functions.astra
cargo run -p astra -- check examples/control_flow.astra
cargo run -p astra -- disassemble examples/fibonacci.astra
```

Para executar o binário diretamente:

```bash
cargo build --release -p astra
./target/release/astra run examples/fibonacci.astra
```

No Windows, use `target\release\astra.exe`. Opcionalmente, `cargo install --path crates/cli` instala o comando `astra` no diretório de binários do Cargo.

## Sintaxe

```python
a = 0
b = 1

while a < 100:
    print(a)
    next_value = a + b
    a = b
    b = next_value
```

A versão atual contém código-fonte com extensão `.astra`, indentação por espaços, comentários, variáveis globais e locais, funções com parâmetros e retorno, chamadas recursivas, listas e dicionários mutáveis, literais, aritmética, operações booleanas de curto-circuito, comparações, `if/else`, `while`, `for/in`, `range()`, `break`, `continue`, `pass` e `print()`.

### CLI

| Comando | O que faz |
| --- | --- |
| `astra run arquivo.astra` | Compila em memória e executa na VM |
| `astra run arquivo.astra --stats` | Reporta instruções e métricas do heap no stderr |
| `astra run arquivo.astra --max-steps 100000` | Limita a quantidade de instruções executadas |
| `astra check arquivo.astra` | Analisa a sintaxe, valida semântica das funções e verifica bytecode sem executar |
| `astra disassemble arquivo.astra` | Exibe instruções, constantes referenciadas e posições |
| `astra --version` | Mostra a versão |

O limite de instruções é opt-in; programas podem entrar em loops infinitos. Não é um sandbox nem um runtime seguro para código hostil.

### Módulos e objetos (0.5)

```python
import geometry as geo
print(geo.area(6, 7))

class Counter:
    def __init__(self, start):
        self.value = start
    def add(self, amount):
        self.value = self.value + amount
        return self.value

counter = Counter(10)
print(counter.add(5))
```

- `import nome [as alias]`: resolve arquivos irmãos `nome.astra` do programa de entrada, com namespaces separados. A inicialização ocorre uma vez por execução; ciclos são rejeitados. Todos os módulos referenciados são carregados e analisados antes da execução.
- Classes no nível do módulo, construtores posicionais `__init__`, atributos dinâmicos de instância e métodos associados ao receptor. Instâncias e métodos vinculados participam do GC.
- Não há ainda herança, decoradores, atributos de classe definidos por código, `from ... import`, pacotes, exportações graváveis, exceções tratáveis ou compatibilidade integral com Python.

```bash
cargo run -p astra -- run examples/oop.astra
cargo run -p astra -- run examples/modules_main.astra
```

## Organização

| Crate | Responsabilidade |
| --- | --- |
| `astra-syntax` | Lexer, parser Pratt, AST e diagnóstico sintático |
| `astra-bytecode` | Valores, instruções, programa e desmontagem |
| `astra-compiler` | Geração de bytecode, tabela de símbolos e saltos |
| `astra-stdlib` | Implementação nativa das bibliotecas padrão, independente da VM |
| `astra-vm` | VM de pilha, operações e erros de runtime |
| `astra` | Interface de linha de comando e testes de integração |

Fluxo: código → lexer → parser → AST → compilador → bytecode em memória → máquina virtual com pilha de operandos.

- [Arquitetura e roadmap](docs/ARCHITECTURE.md)
- [Especificação inicial](docs/LANGUAGE.md)
- [Roadmap e critérios de aceite](docs/ROADMAP.md)
- [Resultados de validação](docs/VALIDATION.md)

## Limitações

Inteiros são de 64 bits com overflow verificado, não inteiros arbitrários do Python. Floats são `f64`. Funções são definidas apenas no módulo, com parâmetros posicionais e escopo local; não há closures, funções aninhadas, argumentos opcionais, herança, pacotes, exceções tratáveis, JIT, serialização de bytecode ou REPL. A sintaxe e o bytecode ainda podem mudar, e nenhum ganho de desempenho sobre Python é garantido.

## Exemplo de função (v0.2)

```python
def factorial(n):
    if n <= 1:
        return 1
    return n * factorial(n - 1)

print(factorial(5))
```

## Exemplo de iteração (v0.3)

```python
for i in range(10):
    if i % 2 == 0:
        continue
    print(i)
```

## Collections (v0.4)

```python
scores = [10, 20]
append(scores, 30)
record = {"scores": scores}
record["scores"][0] = 15
print(record, len(scores))
```

Listas e dicionários usam um heap pertencente à VM. Atribuições e argumentos compartilham referências; ciclos são permitidos e podem ser impressos/comparados sem recursão infinita. O heap usa coleta mark/sweep em pontos seguros, preservando referências vivas e reutilizando slots de objetos inalcançáveis. Chaves de dicionário: str, int, bool e None. A API inicial usa funções `append`, `keys` e `len`.

## Benchmarks and validation

```bash
python tools/check_workspace.py
python tools/generate_differential.py
python tools/benchmark.py --reference-only
python tools/benchmark.py --runs 7 --json benchmark-results.json
```

O último comando compila Astra em release e compara programas equivalentes com o Python do mesmo computador; verifica a saída antes de medir e alterna a ordem das repetições. O tempo medido inclui o startup de cada processo. Não foram medidos ganhos de velocidade nesta versão. Os testes diferenciais usam apenas a parte da sintaxe compatível com Python.

O checkpoint de desempenho antecipado, resultados A/B e critérios de regressão estão em [docs/PERFORMANCE.md](docs/PERFORMANCE.md).

## Bibliotecas padrão (0.6)

```python
import math
import statistics as stats
import json
import random

random.seed(7)
print(math.sqrt(144))
print(stats.mean([12, 15, 18]))
print(json.dumps({"resultado": math.factorial(5)}))
```

Cinco módulos nativos: `math`, `statistics`, `random`, `time` e `json` (subconjuntos; não são bibliotecas Python executadas pela Astra). Confira as APIs, diferenças de compatibilidade e a proposta de `tkinter` em [docs/STDLIB.md](docs/STDLIB.md), e o inventário dos módulos em [docs/STDLIB_INVENTORY.md](docs/STDLIB_INVENTORY.md). Exemplo: `cargo run -p astra -- run examples/stdlib.astra`.
