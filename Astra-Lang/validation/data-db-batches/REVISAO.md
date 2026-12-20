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

As cinco suítes novas somam **54 testes**:

| Suíte | Testes | Cobertura principal |
|---|---:|---|
| `f35_database` | 14 | Tipos e alias, lotes, constraints, transação externa, CTE/trigger, limites agregados, prefixo, permissões e orçamento com banco persistente |
| `f36_data` | 13 | Nulos, agregações/filtros contra SQLite, ordenação estável, Decimal, comparação acima de 2^53, planos decodificados e orçamento fatal |
| `data_db_integration` | 8 | Chave composta, ordem/identidade, limites de join, custo de campos longos, SQL diferencial, DAO.one e lote/paginação ORM |
| `f35_bulk_orm` | 9 | Update/delete/upsert em lote, constraints e FK, transação externa, chave UNIQUE, defaults, colunas não mapeadas, validação e limite de 10 mil itens |
| `f36_order_by` | 10 | Ordenação composta versus SQLite, direções, nulos, estabilidade/identidade, tipos exatos, limites de linhas/bytes e orçamento |

Os helpers fazem encode/decode de ASTC, usam GC com limiar 1 e confrontam
especialização ligada e desligada. Também foram executadas as suítes existentes
`f16`, `language09`, `f32_patterns` e `native29` durante a integração.

Comando direcionado:

```sh
cargo test --locked -p astra --test f35_database --test f36_data --test data_db_integration --test f35_bulk_orm --test f36_order_by --test f16 --test language09 --test f32_patterns --test native29
```

O exemplo `examples/data_db_batches.astra` está integrado a
`tools/check_examples.py`: fonte, ASTC e especialização desligada devem produzir
a mesma saída, com tipos e permissão de banco habilitados. O segundo exemplo,
`examples/data_order_bulk.astra`, verifica update/delete/upsert, uma coluna
não mapeada preservada e ordenação de carteira/valor/id confrontada com SQL.

### Continuação solicitada durante a CI

O primeiro commit, `4e002caea306b5466e3018c9577d80d5461bb6cf`, recebeu
**14/14 checks e 7/7 workflows com sucesso**, confirmados às **20h17 de
Brasília**. A continuação na mesma PR acrescenta três operações em lote no ORM
e `astradata.order_by`, com 19 testes adicionais aos 35 do primeiro bloco.

O upsert conserva a semântica SQLite: UNIQUE nullable não dá identidade a
None, e uma coluna não mapeada NOT NULL sem DEFAULT pode impedir a tentativa
de INSERT antes do caminho de atualização. A ordenação usa uma arena plana
de referências e passes estáveis, sem cópias dos textos nem mutação da entrada.
O orçamento de comparações é estimado antecipadamente; não é um teto de CPU.

### Gate completo local

Concluído em **20/12/2026, 20h23 de Brasília**, com
`python3 tools/release_check.py` retornando código zero:

- Estrutura UTF-8, manifests, dependências e lockfile verificados.
- `cargo fmt --all -- --check` e Clippy de todos os targets, com `-D warnings`.
- **765 testes Rust em debug e 765 em release**, sem falhas ou ignorados.
- Quatro testes do harness de benchmarks existente e dois do adaptador ODBC.
- Verificação funcional do catálogo e sete grupos de regressão do gerenciador.
- Build release do workspace e benchmark geral existente com 21 repetições.
- 34 exemplos checados e compilados; 33 comparados em três modos. O exemplo
  gráfico restante não é aberto pelo gate.
- 22 trechos do guia checados, 21 saídas verificadas e cinco exemplos do guia
  nativo executados, incluindo o lote SQLite atualizado e HTTP local.

O HTML do manual foi gerado com Pandoc; os 11 capítulos e links internos
foram verificados. O binário Chrome/Chromium não está instalado neste executor
(há apenas um launcher), portanto layout e interação do manual não foram
validados localmente. O workflow **Manual Astra** executa essa validação com
Chrome na CI. Não se confunde esse limite local com uma falha observada no HTML.

### Falha de limpeza observada no Windows

A CI de catálogo do commit `24d963e` compilou e passou pelas assertions da
distribuição isolada, mas falhou na saída de TemporaryDirectory ao excluir
`Entrega isolada/astra.exe`, com **PermissionError / WinError 32**.
[Execução e log da falha](https://github.com/brunokamino/Portofolio/actions/runs/50694403256/job/156428775969).
O processo que manteve o arquivo em uso não foi identificado pelo teste.

O ajuste limita-se ao teardown: após verificar código de saída e resultado
do aplicativo isolado, o harness exclui o executável copiado com até 25
tentativas espaçadas de 0,2 s, somente para erros Windows 32/33. Outras
permissões e bloqueios persistentes continuam propagados. Assertions e
operações de pacotes não são repetidas nem ignoradas. Quatro testes do helper
cobrem sucesso imediato, erro transitório, erro persistente e outra permissão,
com a espera simulada. A VM e o binário medido permanecem inalterados.

Após o ajuste, passaram localmente `python3 tools/test_executable_cleanup.py`
(quatro testes), `python3 tools/check_registry.py target/release/astra` e
`python3 tools/check_registry_failures.py target/release/astra` (sete grupos).
Os códigos Windows foram simulados nos testes unitários em Linux; a execução
real no Windows é verificada pelos checks do commit publicado. O SHA do
binário release permanece igual ao do relatório de desempenho.

## Método das medições

O [relatório JSON](benchmark.json) preserva todas as amostras, medianas,
mínimos/máximos, contadores e hashes dos executáveis. O script é
[`tools/benchmark_data_db.py`](../../tools/benchmark_data_db.py).

- Baseline: snapshot `d998cfdf`, compilado em release. A revisão comparou 75
  fontes/manifests de crates contra `7141655`; apenas packages.rs, registry.rs
  e project.rs diferem. VM, parser, compilador, stdlib e kernels exercitados
  são equivalentes. Isso não faz do binário uma compilação exata de `7141655`.
- Candidato: continuação de `4e002ca` com as mudanças F35/F36, também release, mesma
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

Rodada final em **20/12/2026, 20h22 de Brasília**, Linux x86_64, Rust 1.100.1,
SQLite incorporado 3.45.0 e Python 3.12.16 no harness. **18 cenários,
240 amostras medidas e 48 aquecimentos, todos aprovados**, sem divergência
nas validações. Candidato medido:
`01027e185e929b7847708bc1ec0f15b71627606a98f14230ce4ba70d1aa8e1c9` (SHA-256).

Tempos abaixo são medianas. Operação exclui preparação e validação;
processo inclui ambas, compilação/importação, impressão e encerramento.
Os fatores dividem a mediana anterior pela nova mediana. A matriz mede
inserção SQLite e join; order_by e os novos métodos update/delete/upsert
do ORM foram validados funcionalmente, sem benchmark específico nesta entrega.

### SQLite: execute individual anterior versus lote de 1.000

| Registros | Armazenamento | Operação anterior → lote (ms) | Fator na operação | Processo anterior → lote (ms) | Fator no processo |
|---|---|---:|---:|---:|---:|
| 1.000 | Memória | 2,221 → 0,562 | 3,95× | 5,867 → 4,403 | 1,33× |
| 1.000 | Arquivo | 4,418 → 2,608 | 1,69× | 10,289 → 9,485 | 1,08× |
| 10.000 | Memória | 21,671 → 5,336 | 4,06× | 34,674 → 18,631 | 1,86× |
| 10.000 | Arquivo | 25,454 → 9,791 | 2,60× | 40,736 → 24,983 | 1,63× |
| 50.000 | Memória | 107,782 → 27,206 | 3,96× | 161,222 → 81,077 | 1,99× |
| 50.000 | Arquivo | 114,569 → 32,089 | 3,57× | 177,052 → 86,694 | 2,04× |

Todas as variantes usam uma transação externa, evitando confundir batching
com redução de commits. Os lotes de 100 e o execute individual do candidato
também foram medidos e estão no JSON.

**Há custo de memória nos lotes.** Para 50.000 linhas:

| Armazenamento | RSS anterior (KiB) | RSS lote 1.000 (KiB) | Variação | RSS lote 100 (KiB) | Operação lote 100 (ms) |
|---|---:|---:|---:|---:|---:|
| Memória | 27.108 | 29.016 | 7,04% | 27.416 | 31,621 |
| Arquivo | 27.056 | 29.080 | 7,48% | 27.428 | 36,889 |

Um lote menor é uma alternativa quando o pico de memória importa mais que
o menor tempo medido. O caminho de execute individual não melhorou
uniformemente. A tabela abaixo mostra a variação da mediana do candidato
sem batching contra o execute individual anterior; valores positivos indicam
maior tempo na amostra. As faixas completas estão no JSON, e cinco medições
não sustentam uma afirmação de ausência de toda regressão de desempenho.

| Registros | Memória: variação da operação individual | Arquivo: variação da operação individual |
|---|---:|---:|
| 1.000 | +3,90% | −1,74% |
| 10.000 | +2,97% | −1,65% |
| 50.000 | +1,85% | +0,68% |

### Join: 50.000 linhas de cada lado

| Chaves / modo | Operação anterior → nativa (ms) | Fator na operação | Fator no processo | RSS anterior → nativo (KiB) |
|---|---:|---:|---:|---:|
| Únicas / inner | 185,887 → 34,104 | 5,45× | 1,87× | 69.360 → 56.888 (−17,98%) |
| Únicas / left | 152,567 → 33,319 | 4,58× | 1,67× | 71.672 → 59.252 (−17,33%) |
| Duplicadas / inner | 168,405 → 42,730 | 3,94× | 1,59× | 74.456 → 77.172 (+3,65%) |
| Duplicadas / left | 155,019 → 54,605 | 2,84× | 1,38× | 75.676 → 78.412 (+3,62%) |

Os casos duplicados usam até duas linhas por chave: retornaram 89.163 pares
no inner e 92.105 no left, abaixo do teto de 100.000. Cada par e sua ordem
foram verificados, incluindo os sem correspondência. As massas menores e
suas amostras também estão no JSON.

O código final libera o índice antes de materializar a saída. A redução
das alocações contadas pela VM não implica redução uniforme de RSS: os joins
com duplicatas ainda consomem mais memória que a baseline.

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
