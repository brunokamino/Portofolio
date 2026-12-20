# AstraData e AstraDB · revisão F35/F36

Registro iniciado em **20/12/2026, 20h05 de Brasília (UTC−03:00)**.
Base de integração: `714165559150389f6838c8ecb808d3b930777b77`, após o merge do PR #27.
As alterações foram isoladas na branch `astra/data-db-batches-v1`.

## Problemas reproduzidos e mudanças

1. **Escrita após limite de passos.** Antes, a ponte capturava o orçamento
   SQLite antes de cobrar a conversão dos parâmetros. Um UPDATE de 500 linhas
   com texto de 4.096 bytes e `--max-steps 6000` podia persistir e depois falhar
   ao cobrar o trabalho. O saldo agora é compartilhado e atualizado antes da
   escrita. O teste reabre um banco em arquivo e verifica que nada foi atualizado.
2. **Panic na ordenação.** Validar todos os itens apenas contra um primeiro
   inteiro permitia misturar float e Decimal; o callback podia executar
   `unwrap()` em uma comparação inexistente. Agora a família incompatível é
   rejeitada como ValueError, sem alterar a entrada.
3. **Leitura excessiva de DAO.one.** A implementação carregava tudo para só
   depois verificar duplicidade; acima de 10.000 linhas ocorria DatabaseError.
   A leitura para após duas linhas e produz o ValueError de cardinalidade.
4. **Lotes e transações.** `executemany` reutiliza o statement, valida os
   parâmetros e usa savepoint. O authorizer classifica as operações no SQLite,
   incluindo CTEs, comentários e triggers. A limpeza desliga o callback antes
   do rollback. Há testes de falha no meio, efeitos de trigger, RELEASE com
   chave estrangeira diferida e perda da transação externa pelo próprio motor.
5. **Dados em memória.** O join usa Rust e suporta chaves compostas, sem mudar
   a ordem dos pares nem copiar os dicionários de origem. Limites incluem
   cardinalidade, bytes e trabalho de busca, inclusive nomes de campos longos.
   O índice é liberado antes de alocar a saída. Consultas passam a tratar None
   e distinguem `count()` de `count(campo)`.
6. **Integração de objetos.** DAO oferece lote e estado transacional; Table
   oferece `insert_many` e `page_after`. Migrações aceitam espaços em branco
   entre palavras, incluindo tabs e quebras de linha. O exemplo de pagamentos
   confronta SQL com a consulta em memória e testa uma falha de lote.

## Contratos e compatibilidade

- ASTC continua na versão 9, com leitura de versões antigas. Funções nativas
  novas e o plano `count_nonnull` exigem a VM nova. Uma VM antiga rejeita os
  nomes desconhecidos; não interpreta `count(campo)` como `count()`.
- `astradb` é alias de sqlite3. Conexões e permissões são as mesmas. Não foi
  implementado um motor de banco em Rust nem um driver SQL Server nesta fase.
- O join recebe listas/tuplas de dicionários: até 100.000 linhas por entrada,
  100.000 pares, 1–8 campos e 8 MiB de texto nas chaves. Há teto separado de
  8 MiB para os seletores. O antigo wrapper não impunha os mesmos limites de
  entrada. Float/Decimal não são chaves; True, 1 e "1" permanecem distintos.
- Sem contribuições, a soma continua zero. O oráculo SQL usa
  `COALESCE(SUM(...), 0)`. Ausência de campo é erro, distinta de None.
- Savepoint preserva a transação externa em erros comuns, mas o SQLite pode
  encerrá-la por ON CONFLICT ROLLBACK, RAISE(ROLLBACK), interrupções e alguns
  erros. A mensagem e `in_transaction` permitem identificar esse estado.
- `query_limited` materializa o prefixo, sem cursor persistente. Ordenação e
  agregação SQL podem exigir trabalho antes da primeira linha. Paginação por
  chave depende de unicidade, estabilidade, índice e consistência da aplicação.
- Não houve alteração dos instaladores, dependências Cargo ou versão pública.
  O manual incorpora um capítulo de AstraData/AstraDB e passa a 11 capítulos.

## Validação funcional

As três suítes novas somam **35 testes**:

| Suíte | Testes | Cobertura principal |
|---|---:|---|
| `f35_database` | 14 | Tipos e alias, lotes, constraints, transação externa, CTE/trigger, limites agregados, prefixo, permissões e orçamento com banco persistente |
| `f36_data` | 13 | Nulos, agregações/filtros contra SQLite, ordenação estável, Decimal, comparação acima de 2^53, planos decodificados e orçamento fatal |
| `data_db_integration` | 8 | Chave composta, ordem/identidade, limites de join, custo de campos longos, SQL diferencial, DAO.one e lote/paginação ORM |

Os helpers fazem encode/decode de ASTC, usam GC com limiar 1 e confrontam
especialização ligada e desligada. Também foram executadas as suítes existentes
`f16`, `language09`, `f32_patterns` e `native29` durante a integração.

Comando direcionado:

```sh
cargo test --locked -p astra --test f35_database --test f36_data --test data_db_integration --test f16 --test language09 --test f32_patterns --test native29
```

O exemplo `examples/data_db_batches.astra` está integrado a
`tools/check_examples.py`: fonte, ASTC e especialização desligada devem produzir
a mesma saída, com tipos e permissão de banco habilitados.

### Gate completo local

Concluído em **20/12/2026, 20h09 de Brasília**, com
`python3 tools/release_check.py` retornando código zero:

- Estrutura UTF-8, manifests, dependências e lockfile verificados.
- `cargo fmt --all -- --check` e Clippy de todos os targets, com `-D warnings`.
- **746 testes Rust em debug e 746 em release**, sem falhas ou ignorados.
- Quatro testes do harness de benchmarks existente e dois do adaptador ODBC.
- Verificação funcional do catálogo e sete grupos de regressão do gerenciador.
- Build release do workspace e benchmark geral existente com 21 repetições.
- 33 exemplos checados e compilados; 32 comparados em três modos. O exemplo
  gráfico restante não é aberto pelo gate.
- 22 trechos do guia checados, 21 saídas verificadas e cinco exemplos do guia
  nativo executados, incluindo o lote SQLite atualizado e HTTP local.

O HTML do manual foi gerado com Pandoc; os 11 capítulos e links internos
foram verificados. O binário Chrome/Chromium não está instalado neste executor
(há apenas um launcher), portanto layout e interação do manual não foram
validados localmente. O workflow **Manual Astra** executa essa validação com
Chrome na CI. Não se confunde esse limite local com uma falha observada no HTML.

## Método das medições

O [relatório JSON](benchmark.json) preserva todas as amostras, medianas,
mínimos/máximos, contadores e hashes dos executáveis. O script é
[`tools/benchmark_data_db.py`](../../tools/benchmark_data_db.py).

- Baseline: snapshot `d998cfdf`, compilado em release. A revisão comparou 75
  fontes/manifests de crates contra `7141655`; apenas packages.rs, registry.rs
  e project.rs diferem. VM, parser, compilador, stdlib e kernels exercitados
  são equivalentes. Isso não faz do binário uma compilação exata de `7141655`.
- Candidato: base `7141655` com as mudanças F35/F36, também release, mesma
  toolchain. SHA-256 identifica os artefatos exatos no JSON. O harness copia
  os executáveis antes das amostras para uma recompilação não alterar a rodada.
- Um aquecimento e cinco amostras por variante, em processos/bancos novos,
  alternando a ordem das variantes. Entradas de 1.000, 10.000 e 50.000 linhas.
- SQLite: todas as estratégias usam uma única transação externa para a massa
  inteira, inclusive execute individual. Os lotes têm 100 ou 1.000 linhas e
  incluem custo de fatias e savepoints. Setup e validação ficam fora do timer
  da operação. O timer inclui BEGIN/COMMIT.
- SQLite em arquivo usa uma pasta sob `/workspace`, com filesystem registrado
  no JSON. Não usa o `/tmp` em tmpfs das primeiras verificações. O armazenamento
  físico, cache e durabilidade do host não são inferidos a partir dos tempos.
- Join: casos de chave única/duplicada, modos inner/left e valores nulos;
  cada par e sua ordem são validados. O algoritmo anterior já usava índice
  hash; as medidas avaliam implementação e alocações, não mudança assintótica.
- Banco: valida contagem, soma de centavos, soma ponderada, grupos, nulos,
  Unicode e três linhas amostradas; não compara todas as linhas individualmente.
- Tempo da operação vem de `time.perf_counter()` dentro da Astra. Tempo de
  processo vem do harness. O residual inclui compilação, importações, impressão
  e encerramento; não é um teste isolado de startup. GC normal está incluído.
- RSS máximo e CPU via wait4/ru_maxrss no Linux, e `--stats`, abrangem o processo
  inteiro, incluindo setup e validação. Alocações da VM não equivalem a todas
  as alocações do heap nativo. Cinco amostras não estabelecem significância
  estatística; host compartilhado, sem CPU fixada ou frequência isolada.

Para reproduzir após compilar ambos os executáveis em release:

```sh
python3 tools/benchmark_data_db.py --candidate-exe target/release/astra --baseline-exe /caminho/para/astra-anterior --build-profile release --work-dir target --sizes 1000 10000 50000 --runs 5 --json validation/data-db-batches/benchmark.json
```

## Resultados de desempenho

Rodada final em **20/12/2026, 20h08 de Brasília**, Linux x86_64, Rust 1.100.1,
SQLite incorporado 3.45.0 e Python 3.12.16 no harness. **18 cenários,
240 amostras medidas e 48 aquecimentos, todos aprovados**, sem divergência
nas validações. Candidato medido:
`2a24bc9994917c8e0a852460402ee09a9abe4785d259e019c3b942a57487062e` (SHA-256).

Tempos abaixo são medianas. "Operação" exclui preparação e validação;
"processo" inclui ambas, compilação/importação, impressão e encerramento.
Os fatores dividem a mediana anterior pela nova mediana.

### SQLite: execute individual anterior versus lote de 1.000

| Registros | Armazenamento | Operação anterior → lote (ms) | Fator na operação | Processo anterior → lote (ms) | Fator no processo |
|---|---|---:|---:|---:|---:|
| 1.000 | Memória | 2,223 → 0,579 | 3,84× | 5,864 → 4,061 | 1,44× |
| 1.000 | Arquivo | 4,754 → 2,447 | 1,94× | 10,429 → 8,489 | 1,23× |
| 10.000 | Memória | 21,566 → 5,371 | 4,02× | 34,302 → 17,993 | 1,91× |
| 10.000 | Arquivo | 24,336 → 9,031 | 2,69× | 40,626 → 29,917 | 1,36× |
| 50.000 | Memória | 123,876 → 28,809 | 4,30× | 201,779 → 95,745 | 2,11× |
| 50.000 | Arquivo | 114,443 → 31,845 | 3,59× | 171,649 → 88,494 | 1,94× |

Todas as variantes usam uma transação externa, evitando confundir batching
com redução de commits. Os lotes de 100 e o execute individual do candidato
também foram medidos e estão no JSON.

**O ganho tem custo de memória.** Em 50.000 linhas, lote de 1.000 elevou o RSS
mediano de 27.080 para 29.060 KiB em memória (+7,3%) e de 26.992 para
29.196 KiB em arquivo (+8,2%). O lote de 100 usou respectivamente 27.396 e
27.384 KiB, com tempos de 39,704 e 37,682 ms: é uma alternativa quando o pico
de memória importa mais que o menor tempo medido.

O caminho de execute individual não melhorou uniformemente: em arquivo com
10.000 linhas, a mediana subiu de 24,336 para 26,344 ms (+8,25%), com faixas
sobrepostas de 23,729–26,804 e 23,872–27,581 ms. Em outros casos a diferença
mudou de sinal. Estas amostras não sustentam uma afirmação de ausência de
regressão de desempenho. Houve também uma amostra de 47,689 ms no lote de
1.000 em arquivo com 10.000 linhas, preservada no relatório.

### Join: 50.000 linhas de cada lado

| Chaves / modo | Operação anterior → nativa (ms) | Fator na operação | Fator no processo | RSS anterior → nativo (KiB) |
|---|---:|---:|---:|---:|
| Únicas / inner | 175,447 → 34,266 | 5,12× | 1,77× | 69.288 → 56.780 (−18,1%) |
| Únicas / left | 165,153 → 36,675 | 4,50× | 1,75× | 71.724 → 59.216 (−17,4%) |
| Duplicadas / inner | 162,157 → 40,182 | 4,04× | 1,49× | 74.492 → 77.132 (+3,54%) |
| Duplicadas / left | 175,156 → 39,834 | 4,40× | 1,61× | 75.640 → 78.416 (+3,67%) |

Os casos duplicados usam até duas linhas por chave: retornaram 89.163 pares
no inner e 92.105 no left, abaixo do teto de 100.000. Cada par e sua ordem
foram verificados, incluindo os sem correspondência. Com 10.000 linhas por
lado, os fatores na operação variaram de 3,82× a 6,36×; com 1.000, de 5,04×
a 6,44×. O JSON mantém as amostras e os fatores de processo correspondentes.

Durante a revisão, o índice foi liberado antes da materialização dos pares.
Uma comparação pareada de desenvolvimento mostrou redução de RSS de cerca
de 8,8–8,9% nos casos únicos e 3,6–3,7% nos duplicados frente ao primeiro
candidato nativo. A tabela acima já usa o código final e mantém explícito
que os casos duplicados ainda consomem mais RSS que a baseline.

Esses números comparam **duas versões da Astra**, sem JIT opcional. Python
apenas conduz a medição. Não são uma comparação contra CPython ou Rust puro,
nem uma promessa de ganho geral da linguagem. Houve dispersão em várias
amostras; use medianas, faixas e custo de memória ao escolher o tamanho do lote.

## Pendências

Continuam fora do escopo: cursor persistente, pool, cancelamento explícito,
drivers nativos SQL Server/PostgreSQL/MySQL, colunas tipadas, Arrow/Parquet e
janelas. O exemplo em memória não valida um servidor SQL Server real. A carga
de dez milhões de linhas do roadmap exige outra representação e não foi
executada. O MSRV declarado permanece 1.74, mas a validação local desta etapa
usa Rust 1.100.1; não foi realizada uma matriz local de versões do compilador.

As verificações locais e os checks da CI são registros separados. Os checks
da pull request identificam o commit publicado e os resultados por plataforma.
