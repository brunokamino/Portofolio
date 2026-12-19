# Astra Language

**[AstraPad++ · iniciar e personalizar o editor](docs/ASTRAPAD.md)** · [Aplicativo em Astra](crates/cli/apps/pad.astra)

[Próxima versão experimental · instalação, consultas, módulos opcionais e limites](docs/NEXT.md) · [Exemplo MIS](demos/mis.astra)

[Roadmap até 1.0](docs/ROADMAP.md) · [Bibliotecas nativas e permissões](docs/NATIVAS.md) · [Revisão e testes](validation/f29-f35/REVISAO.md)

**Astra** é uma linguagem experimental de programação inspirada na legibilidade do Python, desenvolvida com compilador de bytecode e máquina virtual escritos em Rust.

**0.12.0 em desenvolvimento** · [Pacotes e compatibilidade](docs/RELEASE.md) · [Ferramentas](docs/TOOLS.md) · [Desempenho](docs/PERFORMANCE.md)

A VM executa bytecode sem depender do CPython. A janela opcional usa Tcl/Tk. Para usar um pacote já compilado, extraia o ZIP, abra o terminal nessa pasta e execute `./astra run examples/automation.astra -- --name Bruno`. No Windows use `.\astra.exe` no lugar de `./astra`.

[**Guia em português**](docs/GUIA_PT_BR.md) · [Exemplos de código](docs/GUIA_PT_BR.md#variaveis) · [Relatório por carteira](docs/GUIA_PT_BR.md#relatorio) · [Astra e Python](docs/GUIA_PT_BR.md#comparacao)

[Instaladores e integração com Python](docs/INSTALACAO.md) · [Como compilar e testar os instaladores](docs/RELEASE.md)

## Novidades da 0.12

[F28 · AstraNum em Rust](docs/ASTRANUM.md) · [Exemplo executável](examples/astranum28.astra) · [Desempenho e memória](validation/f28/REVISAO.md)

[F21–F25 — VM, tipos, objetos, paralelismo e bibliotecas](docs/F21_F25.md) · [Diário de revisão](validation/f21-f25/REVISAO.md) · [Exemplo integrado](examples/bibliotecas25.astra)

[F26 e F27 · Confiabilidade, semântica e desempenho](docs/F26_F27.md) · [Matrizes e memória](validation/f26-f27/REVISAO.md)

Use a VM atual para imagens ASTC 7. Execute `astra run examples/bibliotecas25.astra --types` para verificar contratos de coleções, enumerações e métodos genéricos.

[F20 — Tipos em decisões e parâmetros](docs/F20.md) · [Exemplo de fluxo](examples/fluxo20.astra)

[Guia F17–F19](docs/F17_F19.md) · [Exemplo de tipagem](examples/tipos18.astra) · [Interfaces e propriedades](examples/contas19.astra)

Experimente `astra run examples/contas19.astra --types`. Para manter as anotações informativas, execute sem essa opção.

## Novidades da 0.11

[Atualização e reversão](docs/INSTALACAO.md), [consultas em memória e métodos de classe em laços paralelos](docs/F16.md).

## Novidades da 0.10

[F15 — desempenho, memória e métodos de classe](docs/F15.md). Execute `astra run examples/fabrica15.astra` para ver uma fábrica herdada criar uma instância da subclasse.

## Novidades da 0.9

[Guia da 0.9](docs/ASTRA_09.md) · [Resultados e limitações](docs/REVISAO_09.md)

A 0.9 acrescenta consultas em memória, operações vetoriais, coleções, herança com `super()`, métodos estáticos e execução paralela isolada. Experimente `astra run examples/relatorio09.astra --stats`.

## Novidades da 0.8

Agrupe declarações com `vars:`, escolha um valor padrão para `None` com `??`
e passe o resultado como primeiro argumento de uma função com `|>`.
A atribuição pode continuar na linha seguinte com recuo.

```astra
def ajustar(valor, acrescimo):
    return valor + acrescimo

vars:
    carteira = "ADM"
    bonus: int
    risco =
        {
            "ADM": 1500,
            "BPG": 900,
        }
    total =
        risco.get(carteira) ?? 0 |>
        ajustar(bonus ?? 250)

print(f"{carteira} = {total}")
```

Execute `./astra run examples/declarations.astra` para obter `ADM = 1750`.
Consulte as [regras de continuação e precedência](docs/LANGUAGE.md#f131-multiline-expressions-and-declarations).

## Novidades da 0.7

Execute `./astra run examples/roadmap07.astra` para testar geradores, filtros,
decoradores e herança simples. Veja os [recursos e limites](docs/LANGUAGE.md#f12-language-subset-in-07)
e os [testes do ciclo](docs/VALIDATION.md#f11-and-f12).

## Quick start

Requisitos: Rust com Cargo (1.74 ou mais recente), terminal e Git. O Cargo.lock fixa as dependências externas. Use --locked para manter as versões.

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
- Classes no nível do módulo, construtores `__init__`, atributos dinâmicos de instância e métodos associados ao receptor. Instâncias e métodos vinculados participam do GC.
- Não há ainda herança, decoradores, atributos de classe definidos por código, exportações graváveis ou compatibilidade integral com Python.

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

Inteiros são de 64 bits com overflow verificado, não inteiros arbitrários do Python. Floats são `f64`. Funções admitem argumentos nomeados e padrões escalares. Ainda faltam closures, funções aninhadas, herança e JIT. Apenas exceções explícitas são capturáveis. A sintaxe e o bytecode ainda podem mudar, e nenhum ganho de desempenho sobre Python é garantido.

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

O último comando compila Astra em release e compara programas equivalentes com o Python do mesmo computador; verifica a saída antes de medir e alterna a ordem das repetições. O tempo medido inclui o startup de cada processo. Consulte as medições por programa e a regressão de inicialização no relatório de desempenho. Os testes diferenciais usam apenas a parte da sintaxe compatível com Python.

O checkpoint de desempenho antecipado, resultados A/B e critérios de regressão estão em [docs/PERFORMANCE.md](docs/PERFORMANCE.md).

## Biblioteca padrão da Astra 0.8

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

A Astra 0.8 oferece 67 funções e três constantes em 14 módulos, incluindo o botão opcional de `tkinter`. O [guia em português](docs/GUIA_PT_BR.md) reúne as assinaturas, os limites e exemplos com as respectivas saídas. Consulte também o [roadmap da biblioteca](docs/STDLIB.md) e o [inventário de módulos](docs/STDLIB_INVENTORY.md).

Para executar o exemplo, use `cargo run -p astra -- run examples/stdlib.astra`.
