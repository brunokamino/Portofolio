# Changelog

## 0.12.0 em desenvolvimento

### Base F37–F40 · 21/12/2026 · 21h57 de Brasília

- F37. `min` e `max` rejeitam grupos que misturam Decimal e float em qualquer ordem. Inteiros continuam compatíveis com cada família separadamente.
- F38. A VM classifica exceções de aritmética, indexação e chamadas nativas por tipo. Nomes de campos que incluem mensagens de limites ou permissões preservam o tratamento normal de erros.
- F39. A VM compartilha a contagem de trabalho entre instruções e serviços nativos. Limites principais de consultas, SQL, arquivos e memória ficam em `limits.rs`, com os mesmos valores padrão.
- F40. O despacho de funções internas e o tratamento de falhas saem do laço principal. O ORM reutiliza a conversão de entidades em `insert_many`.
- [Escopo, invariantes e validação](docs/BASE_F37_F40.md). ASTC 9, dependências e instaladores permanecem inalterados.

### Validação Windows · PR #28 · 20/12/2026 · 20h28 de Brasília

- O teste de distribuição isolada passa a remover explicitamente o executável temporário com tentativas limitadas para erros Windows de compartilhamento/bloqueio (32/33). Erros funcionais, outras permissões e bloqueios persistentes continuam falhando. Correção motivada por uma falha de limpeza observada na CI, sem alteração da VM ou dos instaladores.

### Continuação AstraData/AstraDB · PR #28 · 20/12/2026 · 20h18 de Brasília

- ORM ampliado com `update_many`, `delete_many` e `upsert_many`, reutilizando os lotes transacionais. Upsert exige chave única e preserva colunas não mapeadas pela entidade.
- `astra.data.order_by` oferece ordenação nativa por até oito colunas, direções individuais, nulos e estabilidade nos empates, preservando a entrada e as referências às linhas.
- Novo exemplo de operações em lote e ordenação comparada com SQL, integrado à verificação de fonte/ASTC/especialização. [Contratos e exemplos](docs/DADOS_BANCOS.md).

### AstraData e AstraDB · F35/F36 · 20/12/2026 · 20h05 de Brasília

- `astradb` identifica a ponte SQLite existente. Incluídos `executemany` nativo com savepoint, `in_transaction` e `query_limited`. DAO.one lê até duas linhas; o ORM oferece `insert_many` e paginação `page_after` por chave estável.
- Corrigida uma escrita SQLite que podia persistir antes de falhar na cobrança do orçamento. Lotes validam parâmetros antes de escrever e retiram callbacks antes de rollback. Limitações de rollback da transação externa pelo próprio SQLite estão documentadas.
- `astra.data.join` delega a um kernel Rust, com chaves simples ou compostas, ordem e identidade preservadas, nulos, duplicatas e limites explícitos de entrada, saída, bytes e trabalho.
- Consultas em memória ignoram nulos nas agregações, oferecem `count(campo)` e ordenam None de modo estável. Mistura incompatível de Decimal/float gera ValueError em vez de panic. A migração SQLite aceita quebras de linha entre palavras.
- Mantido ASTC 9; novas APIs e `count(campo)` exigem a VM atualizada. Sem mudança dos instaladores. [Guia e exemplo](docs/DADOS_BANCOS.md) · [Testes, medições e pendências](validation/data-db-batches/REVISAO.md).

### Catálogo de pacotes · PR #27 · 20/12/2026 · 19h42 de Brasília

- Instalação por nome e versão de `itertools` e `collections`, com restauração local, atualização compatível e retorno a uma versão exata. Atualizações de módulos Astra compatíveis preservam o executável da linguagem.
- Corrigida a perda de dependências quando dois comandos alteravam `astra.lock` ao mesmo tempo. As alterações agora têm exclusão por projeto e publicam o cache completo antes do arquivo de dependências.
- Restauração, verificação e execução rejeitam inconsistências de versão e cache. A restauração também detecta módulos locais que escondem um pacote do catálogo.
- Retorno a um conteúdo já armazenado reutiliza o cache validado. A escolha de versões mantém apenas o melhor candidato e `verify` lê o arquivo de dependências uma vez.
- Testes das sete funções, aplicativo distribuído sem os fontes e sete grupos de regressão do gerenciador. Verificações do catálogo incluídas no gate de release e em CI para Linux, Windows e macOS. [Registro e limites](validation/catalogo-pr27/REVISAO.md).

### Execução e distribuição · PRs #22 a #25

- O parser usa menos memória e a VM reconhece reduções aritméticas, atualizações de listas e métodos simples. Quando as duas operações do lote são somas inteiras, a VM escolhe a operação antes do laço e verifica cada resultado antes de gravar o lote.
- A compilação opcional com Cranelift permite executar reduções compatíveis com `--jit`. A [comparação com CPython e Rust](docs/DESEMPENHO_JIT.md) descreve os limites.
- Os nove pacotes usam a compilação padrão. Language inclui o exemplo de redução, o gráfico e as amostras da comparação com JIT. O número continua 0.12.0-dev. Instale em outra pasta.

### Métodos e janelas · 20/12/2026

- A VM memoriza até três resoluções por entrada de método e dispensa essa tabela em programas sem classes.
- `tkinter.button` aceita uma segunda ação e uma mensagem opcional. A chamada original de três argumentos continua disponível. [Guia e exemplos](docs/METODOS_E_JANELAS.md).
- Sem alteração do formato ASTC. As novas chamadas de cinco e seis argumentos precisam da VM atualizada.

### Integração F32/F35 · 19/12/2026

- super cooperativo, genéricos de classe com até oito parâmetros, métodos de
  aridades diferentes, reflexão de instâncias e registro na criação de classe.
- Filtros Column, relações explícitas e migração sequencial SQLite. Ferramenta
  Python opcional para SELECT via ODBC. Consulte [limites e uso](docs/OBJETOS32.md).
- A emissão passa para ASTC 9. A VM aceita versões 1 a 9. Recompile código com super e genéricos para obter as novas regras.

### F32 · Objetos e persistência · 19/12/2026

- [Classes e dados](docs/OBJETOS32.md). Herança múltipla, contratos abstratos,
  membros protegidos e finais, classes de dados, genéricos, sobrecarga e reflexão.
- A CLI passa a priorizar os módulos embutidos astra.orm e astra.data.
  O compilador gera ASTC 8, exigindo atualização da VM. Leitura legada preservada.

### F32/F35/F36 · 19/12/2026

- Classes e interfaces importadas diretamente podem ser usadas como bases
  e contratos. A ordem de compilação dos módulos passa a considerar dependências.
- A CLI reserva `astra.mvc`, `astra.objects` e `astra.dao` para as novas bibliotecas embutidas.
  Renomeie módulos locais homônimos. [Guia e limites](docs/MVC_DAO.md).

### F30 · 19/12/2026 · 16h50 de Brasília

- Adicionadas `pathlib.mkdir`, `pathlib.makedirs` e `pathlib.listdir` com
  `--allow-io`, limites de listagem e ordenação determinística. Sem dependências
  novas. Arquivos ASTC que usam essas funções exigem a VM atualizada.

### F30 · 19/12/2026 · 16h44 de Brasília

- Adicionadas quatro APIs nativas para leitura e escrita binárias por blocos: `io.open_binary`, `io.read_bytes`, `io.write_bytes` e `io.append_bytes`. O fechamento reutiliza `io.close`.
- Limites por bloco, contabilização de passos, verificação de permissões e testes de regressão incluídos. Sem novos crates; a validação de compilação/CI continua pendente.
- [Contrato](docs/NATIVAS.md#arquivos-binários-f30) · [Registro](validation/f30-binary/REVISAO.md).

### F29–F32, F35, F40 e F45 · 19/12/2026 · 15h36 de Brasília

- Incluídos 10 módulos e 43 funções. A VM oferece SQLite, HTTP, decimais, calendário, IP, UUID, Base64, hashes, HMAC e tokens. Veja [APIs e limites](docs/NATIVAS.md).
- Corrigida a leitura de CSV com 90 mil linhas. Novos leitores em lotes e limite configurável para texto e CSV em memória.
- Tipos aninhados, Optional, Union e tratamento de erros. Agora o build requer compilador C para SQLite e ring. Novos nomes de módulos podem conflitar com módulos locais.
- [Registro de testes e pendências](validation/f29-f35/REVISAO.md).

### F21–F25 · 19/12/2026 · Brasília

- F21 reduz alocações em min e max. A revisão inclui escrita de inteiros em dicionários e leitura de atributos locais.
- F22 verifica chamadas diretas, list[T] e dict[K,V] de um nível com tipos primitivos.
- F23 adiciona enumerações textuais, métodos e funções com um parâmetro genérico T. A leitura de assinaturas foi isolada para controlar o consumo de pilha.
- F24 divide intervalos por índice em parallel for e move os escalares dos lotes.
- F25 acrescenta math.expm1, log1p, copysign, fmod, prod e statistics.median_low e median_high. Revisa soma, médias, mediana, regex e CSV.
- Os novos arquivos usam ASTC 6. A VM carrega versões 1–6. [Guia e limites](docs/F21_F25.md) · [Horários e testes](validation/f21-f25/REVISAO.md).

### F17–F20

- **F17** — reutilização de buffers de linha, transferência de texto dos tokens e compartilhamento de constantes e nomes.
- **F18** — `--types` em check, run e build para arquivos fonte. Inferência local e verificação dinâmica de anotações. ASTC 5 lê imagens 1–4.
- **F19** — `interface`, `implements`, `@property`, `@nome.setter` e membros privados com dois sublinhados iniciais. Uma atribuição externa a um campo privado ou a um método de interface agora falha.
- **F20** — [inferência entre ramos](docs/F20.md), parâmetros e valores padrão com `--types`. Corrige tipos herdados de outro `case` e de valores anteriores a declarações em `vars`.
- [Compatibilidade e validação](docs/F17_F19.md).

## 0.11.0 em desenvolvimento

- **F16** — instaladores Language e Runtime com `--upgrade`, `--rollback` e verificação em blocos. A versão do pacote é lida do Cargo.toml.
- **F14** — projeções usam índices de linha compactos. Consultas sem ordenação deixam de reservar espaço para as chaves de ordenação.
- **F15** — métodos de classe guardados em variáveis globais passam a funcionar em `parallel for`. Métodos vinculados a instâncias continuam locais. ASTC permanece na versão 4.
- [Medições e limites](docs/F16.md).

## 0.10.0 em desenvolvimento

- **F15** — `@classmethod`, `classof` e fábricas herdadas com `super()`.
- **Memória e tempo** — campos compactos, capacidade inicial de mapas pequenos ajustada ao literal, operações inteiras e gravações em listas com menos instruções despachadas.
- **Correções** — rejeição de métodos duplicados e marcações inválidas de métodos no bytecode. A conversão de índices no caminho rápido agora verifica se o valor cabe em `usize`.
- **Compatibilidade** — o leitor ASTC 4 aceita as versões 1 a 3. Arquivos gerados pela 0.10 exigem o novo leitor. [Relatório F15](docs/F15.md).

## 0.9.0 em desenvolvimento

- **F13.2–10** — mapas, compreensões, desempacotamento, testes de pertinência, agregações, especialização da VM, cache e reaproveitamento de memória do coletor.
- **F14** — consultas, operações vetoriais, recuperação seletiva e laços paralelos isolados.
- **Objetos** — `super()`, `@staticmethod`, `isinstance`, `issubclass` e `type_name`.
- **Correções e compatibilidade** — verificação de ancestrais antes da execução e proteção do cache contra mudanças de chave. ASTC 3 lê imagens 1 e 2. Recompile o código para leitores antigos. Veja a [revisão](docs/REVISAO_09.md).

## 0.8.0 em desenvolvimento

- **F13.1** — declarações em grupo com `vars:`, valor padrão com `??` e encadeamento com `|>`. Listas, dicionários, chamadas, assinaturas e atribuições aceitam múltiplas linhas.
- **Correções** — o analisador preserva a posição dos delimitadores e distingue os recuos de continuação dos blocos. O REPL espera a expressão completa. O formatador mantém os recuos de expressões aninhadas.
- **Compatibilidade** — `vars` continua sendo um identificador válido fora do cabeçalho do bloco. O formato ASTC permanece na versão 2.

## 0.7.0 em desenvolvimento

- **F10** — diagnósticos com indicação da coluna, limites de formatação e concatenação, testes de coleta de lixo e 400 casos gerados com resultados do CPython.
- **F11** — cálculo antecipado de expressões inteiras, remoção de instruções inalcançáveis em funções, cache de métodos e acesso otimizado por índice. O cálculo preserva erros de estouro.
- **F12** — compreensões de lista, funções lambda, interpolação, fatias, herança simples, decoradores, geradores, seleção por literal, anotações informativas, exceções explícitas tipadas, atribuições compostas e métodos de coleções e texto.
- **Compatibilidade** — o compilador emite ASTC v2 e a VM ainda lê v1. Os nomes yield e lambda passam a ser reservados. Consulte os limites em docs/LANGUAGE.md.

## 0.6.0 Development

- F5.3b adds keyword calls, scalar defaults, from-imports, packages, context cleanup and immutable tuple, bytes and set snapshots.
- F5.3c adds bounded automation modules. F5.3d uses a modal Tcl/Tk adapter with explicit opt-in.
- F6 adds verified ASTC images and an optional live object cap. F7 brings a REPL, formatter, debugger, LSP client and server, and locked local installs.
- F8 fuses loop dispatch and reuses field keys. F9 adds native validation and experimental distribution tooling.
- Fixed Rust 1.74 dependency resolution, stale handlers on control flow exits and CLI discovery of imports inside protected suites.

- F5.3b adds explicit raise and try/except, verified handler edges, cross-frame unwinding and an exception example.

- Independent native library crate and immutable module registry.
- First subsets of math, statistics, random, time and json; bounded native sequence and JSON operations.
- Python standard library coverage inventory and roadmap for automation, data, GUI, networking and advanced modules.

## 0.5.0 Development — performance checkpoint

- Bounded reusable call-local storage, direct argument movement and checked integer fast paths.
- Two in-process A/B benchmark rounds against the previous VM, with equivalent native Rust references.
- Native Python comparison and configurable baseline regression gate in the benchmark harness.
- Full debug/release regression suite; native workspace/host performance verification remains pending.

## 0.5.0 Development

- Local sibling module resolution, isolated namespaces, import aliases and one-time initialization.
- Classes with positional initializers, instance attributes and bound methods.
- Instance and bound-method GC roots, cycle collection, and regression tests.
- Explicit restrictions on inheritance, circular imports and exception handling.

## 0.4.0 Development

- Mutable lists and insertion-ordered dictionaries; indexed reads/writes, aliases and builtin len/append/keys.
- Collection and Unicode string iteration; structural cycle-aware collection equality and display.
- VM-owned heap with non-moving mark/sweep GC, free-slot reuse and runtime metrics.
- Deterministic Python-oracle fixtures, benchmark programs and validation tooling.

## 0.3.0 Development

- Lazy range objects, for/in, break/continue, nested-loop cleanup and return cleanup.

## 0.2.0 Development

- Functions, positional parameters, lexical local slots, recursion, first-class function values and bounded VM call frames.

## 0.1.0 Foundation

- Lexer, parser, AST, compiler, bytecode VM, arithmetic, control flow and CLI.
- Bytecode structural/dataflow verifier, parser resource guards and baseline integration tests.
