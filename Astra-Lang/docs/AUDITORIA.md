# Auditoria da Astra 0.6.0 Development

## Revisão e limites

A branch padrão `main` aponta para `37a9c04` (0.1.0). A branch
`astra/roadmap-f1-f2` contém todos os commits da main e mais 15.
Seu último commit, `a3146a11d96cb5f9220eb4a6a5b50f36844ba1be` de
2026-12-18, registra a validação dos testes e dos novos casos da biblioteca.
A comparação entre essas pontas cobre 52 arquivos alterados em Astra-Lang.
Não há tags locais de versão.

O histórico consultado no diretório não contém Astra_Continuidade.md,
ZIP de referência ou fontes identificadas como Astra Studio. Não havia
anexo acessível. A comparação externa e a avaliação do Studio continuam
pendentes. A versão 0.6.0 é a mais recente identificada **no GitHub**.
Antes de implementar, ler o documento integralmente, inventariar o pacote
por caminho e hash e comparar conteúdo, APIs e testes. Preservar alterações
exclusivas de cada lado até resolver divergências.

## Estrutura e evolução

Os 59 arquivos rastreados incluem cinco na raiz (manifesto, lockfile,
.gitignore, README e changelog), 23 em crates, sete em docs, dez exemplos,
seis benchmarks e oito ferramentas. Para listar a árvore original completa
a partir de Astra-Lang, usar `git ls-tree -r --name-only a3146a1 -- .`.

| Versão | Evidência no código |
| --- | --- |
| 0.1 | syntax analisa tokens, indentação e AST. compiler gera instruções. bytecode define valores e verifica fluxo e pilha. vm executa. cli oferece run, check e disassemble. |
| 0.2 | def, argumentos posicionais, variáveis locais, funções como valores, retorno e recursão. |
| 0.3 | range preguiçoso, for, break e continue. |
| 0.4 | Listas mutáveis, dicionários ordenados com índice HashMap, índices negativos em listas e strings, len, keys, append, coleta mark/sweep e métricas. |
| 0.5 | Módulos locais, aliases, cache e diagnóstico de ciclos. Classes, inicializadores, campos e métodos vinculados. Reuso de locais e operações inteiras otimizadas. |
| 0.6 | stdlib e registro nativo em bytecode/src/native.rs. math (30 funções e 3 constantes), statistics (7), random (7), time (3) e json (2). Os seis crates usam apenas dependências locais. |

Os documentos cobrem arquitetura, linguagem, desempenho, roadmap,
biblioteca, inventário e validação. Os 212 nomes do inventário são
referências do CPython. A Astra oferece cinco módulos nativos parciais.
As ferramentas incluem verificação estrutural, geração de casos diferenciais,
bundles para Playground e desempenho, executor Rust e harness Python com testes.

## Verificação nativa em Linux x86-64

Executar dentro de Astra-Lang. Usar Rust 1.85.1 salvo indicação contrária.

| Comando ou verificação | Resultado |
| --- | --- |
| `python3 tools/check_workspace.py` | UTF-8, manifestos, dependências, lockfile e bundle aprovados |
| `python3 tools/test_benchmark.py` | 3 testes aprovados em Python 3.12.14 |
| `cargo test --workspace --locked` | 84 aprovados, 0 falhas, também com Rust 1.74.0 |
| `cargo test --workspace --locked --release` | 84 aprovados, 0 falhas |
| `cargo build --workspace --locked --release` | Sucesso, CLI informa 0.6.0 |
| `target/release/astra` com check, disassemble e run | 10 exemplos passaram pelos três comandos, incluindo geometry sem saída própria e modules_main com saída 42 |
| `cargo fmt --all -- --check` | Diferenças em 17 arquivos |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Falhou em verifier.rs linhas 38 e 44 (map_or) e lexer.rs linha 33 (comparações). Reexecutar após correção para revelar outros diagnósticos. |

Os 300 programas diferenciais são casos agrupados da suíte Rust. A execução
usa as expectativas gravadas. Não regeneramos esses arquivos. A suíte inclui
um teste de 1.000 entradas do parser. Windows e macOS permanecem sem validação.

## Desempenho e regressões

Compilamos separadamente a 0.5.0 de `cbf1652` e a 0.6.0 em release com
Rust 1.85.1. Executamos duas vezes
`python3 tools/benchmark.py --runs 15 --skip-build --baseline-exe CAMINHO_05 --max-regression-pct 5`.
As saídas coincidiram com CPython 3.12.14 nas duas versões. Variação positiva
indica aumento do tempo mediano frente à 0.5.0. Tempos incluem inicialização.

| Caso | Rodada 1 | Rodada 2 | 0.6 em ms, rodada 2 | CPython em ms, rodada 2 |
| --- | ---: | ---: | ---: | ---: |
| arithmetic | −1,9% | −3,3% | 12,472 | 15,148 |
| calls | −4,3% | +1,8% | 15,839 | 17,470 |
| collections | +4,6% | −6,2% | 25,936 | 20,231 |
| dictionaries | +1,4% | −1,9% | 20,242 | 14,628 |
| objects | +5,2% | +0,9% | 19,403 | 15,046 |
| startup | −3,4% | −9,0% | 1,046 | 9,103 |

A primeira rodada falhou no limite de 5% em objects. A segunda passou.
Não houve regressão funcional observada nem lentidão acima do limite nas duas
rodadas consecutivas. Repetir em máquina controlada antes de liberar a versão.
Em crates/vm/src/heap.rs, o acesso a strings conta caracteres e depois usa
nth. Medir acessos repetidos em ASCII e Unicode antes de escolher um índice.
Comparar leitura, atualização e inserção em dicionários por tamanho e tipo de
chave, mantendo ordem, igualdade e aliases.

## Compatibilidade e próxima etapa

- A CLI aceitou `let = 7` seguido de `print(let)` e imprimiu 7.
  Rejeitou `let def foo(a):` na coluna 5. Reservar a palavra de imediato
  quebra programas válidos. Especificar primeiro resolução por aridade,
  ambiguidades, recursão e aliases com testes positivos e negativos.
- O exemplo oop imprime 15. Manter esse caso como teste de compatibilidade
  enquanto se decide como separar o legado da sintaxe procedural.
- hello imprime uma variável fixa 0.1 e fibonacci descreve funções e for
  como futuros. Corrigir essas referências na próxima revisão de exemplos.
- Bytecode em memória e VM Rust já existem. Serialização versionada, exceções,
  pacotes, GUI e ferramentas de edição permanecem pendentes nesta árvore.
  A proposta tkinter não comprova a presença do Astra Studio.
