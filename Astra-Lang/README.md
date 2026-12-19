# Astra Language

**0.12.0-dev · Experimental** · [Downloads](https://github.com/brunokamino/Portofolio/releases) · [Instalação](docs/INSTALACAO.md) · [Guia em português](docs/GUIA_PT_BR.md) · [Arquitetura](docs/ARCHITECTURE.md) · [Histórico](CHANGELOG.md)

Astra é uma linguagem para escrever scripts de automação e trabalhar com dados. A sintaxe usa indentação e se inspira em Python. O compilador e a máquina virtual são escritos em Rust. O mesmo executável verifica, compila e roda arquivos `.astra` sem precisar do CPython.

[Como funciona](#do-texto-ao-resultado) · [Evolução](#o-que-mudou-nas-últimas-versões) · [Desempenho](docs/BENCHMARKS.md)

## Experimente com três pagamentos

Em [total.astra](examples/total.astra), o segundo pagamento está ausente. A regra atribui 100 a esse registro e preserva o zero do terceiro pagamento.

```python
import math

pagamentos = [150, None, 0]
total = [x ?? 100 for x in pagamentos] |> math.fsum
print(total)
```

O operador `??` substitui apenas `None`. A lista resultante é `[150, 100, 0]`. O operador `|>` envia essa lista para `math.fsum`, que devolve **250.0**.

## Escolha o ZIP

Na [lista de versões](https://github.com/brunokamino/Portofolio/releases), procure os arquivos da prévia da Astra em **Assets**. O sufixo identifica o sistema operacional. Os arquivos automáticos *Source code* contêm os fontes e exigem compilação.

| Edição | Quando usar | Conteúdo |
| --- | --- | --- |
| **Language** | Para começar ou desenvolver | Motor, console, manual, exemplos e fontes da extensão para VS Code |
| **Runtime** | Para executar scripts | Mesmo motor e console, com um exemplo e os lançadores |
| **Python** | Para chamar a Astra pelo Python | Pacote portátil com o motor nativo e o módulo `astra_runtime.py` |

Extraia o ZIP inteiro. Para Language ou Runtime, abra o instalador `.exe` no Windows ou execute o `.run` no Linux e macOS. Veja os [comandos por sistema e a atualização com backup](docs/INSTALACAO.md). Os binários experimentais não têm assinatura de distribuidor.

Na pasta instalada, execute o exemplo acima.

| Sistema | Comando |
| --- | --- |
| Windows x64 · PowerShell | `.\astra.exe run examples/total.astra` |
| Linux x64 ou macOS Apple Silicon | `./astra run examples/total.astra` |
| Pacote Python extraído | `python astra_runtime.py examples/total.astra` |

## Do texto ao resultado

```mermaid
flowchart TD
    A["Fonte · total = 2 + 3 * 4"] --> B["Lexer · identifica nomes, números e operadores"]
    B --> C["Parser · organiza a expressão"]
    C --> D["Compilador · gera bytecode"]
    D --> E["Verificador · confere as instruções"]
    F["Arquivo ASTC compilado"] --> E
    E --> G["VM · executa e guarda 14 em total"]
    G --> H["Bibliotecas nativas quando chamadas"]
```

| Componente | Fundação 0.1 | Atual 0.12-dev |
| --- | --- | --- |
| **Lexer** | Lia uma linha por vez e marcava a entrada e saída de blocos | Reconhece expressões em várias linhas, interpolação, `??` e `|>` |
| **Parser** | Usava precedência para decidir, por exemplo, que a multiplicação vem antes da soma | Aplica o mesmo princípio a expressões mais ricas e reconhece classes, tipos, consultas e exceções |
| **Máquina virtual** | Executava instruções com pilha, variáveis globais e saltos | Gerencia chamadas, objetos e coleta de lixo, especializa operações frequentes e chama bibliotecas Rust |

[**Veja a árvore da expressão, acompanhe a pilha e compare o Rust das duas versões**](docs/ARCHITECTURE.md)

## O que mudou nas últimas versões

| Versão | O que você pode fazer |
| --- | --- |
| **0.12-dev** | [Multiplicar matrizes com AstraNum](docs/ASTRANUM.md), [consultar SQLite usando objetos](docs/OBJETOS32.md), verificar tipos e [processar dados em lotes](docs/NATIVAS.md) |
| **0.11** | [Verificar, atualizar e reverter uma instalação](docs/INSTALACAO.md) e usar métodos de classe em laços paralelos |
| **0.10** | Criar [fábricas herdadas com `@classmethod`](docs/F15.md) e usar objetos com armazenamento compacto de campos |
| **0.9** | [Filtrar e projetar dados](docs/ASTRA_09.md), usar operações vetoriais e distribuir iterações independentes |

## Quanto tempo a Astra levou em relação ao Python?

Em Linux x64, o CPython 3.12.16 levou **2,77 a 3,89 vezes o tempo da Astra** nos cinco programas de trabalho. A maior diferença entre eles apareceu em dicionários, com 3,94 ms na Astra e 15,32 ms no CPython. O teste isolado de inicialização teve uma razão de 7,03×.

![Tempos da Astra e do CPython para seis programas curtos, em milissegundos](docs/benchmark-linux.svg)

Cada medição inclui a abertura do processo. Em um serviço que permanece em execução, esse custo se dilui. Em multiplicação de matrizes 1024 × 1024 com quatro threads solicitadas, o **NumPy** fez o cálculo em **18,49 ms** e a **AstraNum** em **56,79 ms**. A escolha da biblioteca e o tamanho da tarefa mudam o resultado.

[**Ver tempos por sistema, dados brutos e reprodução**](docs/BENCHMARKS.md) · [Matrizes e uso de memória](validation/f28/REVISAO.md)

## Explore a documentação

| Quero explorar | Onde começar |
| --- | --- |
| Sintaxe, funções e coleções | [Manual](docs/GUIA_PT_BR.md) e [programas completos](examples/) |
| Objetos, herança e SQLite | [Guia de objetos](docs/OBJETOS32.md) e [contas32.astra](examples/contas32.astra) |
| Arquivos, rede e permissões | [Bibliotecas nativas](docs/NATIVAS.md) |
| Matrizes e desempenho | [AstraNum](docs/ASTRANUM.md) e [medições](validation/f28/REVISAO.md) |
| Ferramentas e próximos passos | [CLI](docs/TOOLS.md), [roteiro até 1.0](docs/ROADMAP.md) e [registro de versões](CHANGELOG.md) |

## Compilar a partir do código-fonte

Com Rust estável e Cargo, execute na raiz do repositório.

```sh
cd Astra-Lang
cargo build --locked --release
cargo run --locked --release -p astra -- run examples/total.astra
cargo test --locked --workspace
```

O executável fica em `target/release/`. Para construir os ZIPs, consulte [compilação e distribuição](docs/RELEASE.md).

## Mapa do projeto

| Diretório | Conteúdo |
| --- | --- |
| [crates](crates/) | Sintaxe, compilador, bytecode, VM, biblioteca padrão e CLI |
| [installer](installer/) | Instalador em Rust, integração Python e testes de instalação |
| [tools](tools/) | Validação, medições e empacotamento |
| [docs](docs/) e [examples](examples/) | Referência e exemplos executáveis |
| [benchmarks](benchmarks/) e [validation](validation/) | Programas de medição e resultados por etapa |
| [editors/vscode](editors/vscode/) | Fontes da extensão para o editor |

**Compatibilidade.** O compilador desta revisão gera ASTC 9. A VM lê imagens de 1 a 9. Recompile os fontes ao atualizar para obter as regras atuais de `super` e genéricos. Use `--types` para verificar anotações em execução. Execute apenas programas confiáveis. O limite `--max-steps` restringe instruções e não isola o processo.
