# AstraData e AstraDB · F35/F36

Esta etapa acrescenta gravação SQLite em lotes, leitura com limite, paginação
por chave e junções nativas em memória. O objetivo é processar dados com
resultados verificáveis, transações explícitas e limites conhecidos.

Use a CLI compilada desta revisão. O número da linguagem continua 0.12.0-dev
e o formato continua ASTC 9. Os instaladores anteriores não contêm estas APIs.

## Paralelismo e memória

Hoje, `parallel for` usa até quatro threads e uma VM por partição no mesmo
processo. Para dividir uma soma de pagamentos, passe valores escalares em
centavos. Deixe conexões, cursores e gravações na VM que abriu o banco.

Para executar arquivos independentes, use
`astra batch --workers 2 --stats a.astra b.astra c.astc`. O processo pode
ser reutilizado, mas cada programa recebe uma VM nova. As respostas saem
na ordem dos arquivos. Um erro interrompe o lote e descarta a saída da
janela atual. Trabalhos com acesso a disco, rede ou banco devem continuar
no comando individual com as permissões adequadas.

Para fontes grandes, experimente `astra check arquivo.astra --stream`.
O compilador descobre os imports e depois emite o programa em páginas.
O texto-fonte ainda fica em memória. Para conferir o resultado, compare
`astra run arquivo.astra` e `astra run arquivo.astra --stream`.

## Um exemplo completo

Na raiz de Astra-Lang:

```sh
cargo build --locked --release -p astra
target/release/astra run examples/data_db_batches.astra --types --allow-db
```

No Windows, use `target\release\astra.exe`. O [exemplo](../examples/data_db_batches.astra)
cria pagamentos fictícios em SQLite, grava entidades em lote, compara o
agrupamento em memória com SQL, pagina por ID e cruza três campos. Os valores
monetários são centavos inteiros. A saída é verificada automaticamente:

```text
Inseridos: 4
ADM 20000 3 2
BPG 8000 1 1
SQL confere: True
Paginas: 2 2 1 4
Juncoes: 4 Digital True
Lote rejeitado
Transacao preservada: True 4
```

O pagamento com valor `None` entra em `count()` e não entra em `count(valor)`.
A tentativa de inserir um lote com ID duplicado não deixa a primeira linha
desse lote gravada e preserva a transação externa nesse erro de unicidade.

## AstraDB: SQLite e APIs de lote

`import astradb as db` é um alias do módulo nativo `sqlite3`. Os dois nomes
compartilham conexões, permissões e comportamento. A ponte é escrita em Rust
com rusqlite; o motor de banco é o SQLite incorporado. O alias não acrescenta
um driver para outro banco.

| API | Contrato |
|---|---|
| `db.executemany(c, sql, batches)` | Executa uma instrução DML para cada lista de parâmetros, prepara a instrução uma vez e devolve a soma das contagens de alteração. |
| `db.in_transaction(c)` | Informa se a conexão tem transação ativa, fora do modo autocommit. |
| `db.query_limited(c, sql, params, max_rows)` | Devolve até `max_rows` linhas, sem solicitar a próxima linha após atingir o limite. `params` é obrigatório; limite de 1 a 10.000. |
| `SQLiteDAO.executemany(sql, batches)` | Delega ao mesmo lote nativo usando a conexão compartilhada. |
| `SQLiteDAO.in_transaction()` | Consulta o estado da conexão compartilhada. |
| `SQLiteDAO.one(sql, params)` | Lê no máximo duas linhas: retorna `None`, uma linha ou lança `ValueError` por duplicidade. |
| `Table.insert_many(objects)` | Valida uma lista de entidades mapeadas e grava com o lote nativo. |
| `Table.update_many(objects)` | Atualiza todos os campos mapeados, exceto a chave, para cada entidade. Chaves inexistentes não inserem linhas. |
| `Table.delete_many(keys)` | Exclui por uma lista de chaves parametrizadas. Chaves inexistentes não contam como alterações. |
| `Table.upsert_many(objects)` | Insere entidades novas ou atualiza os campos mapeados das existentes por uma chave UNIQUE/PRIMARY KEY. |
| `Table.page_after(after, limit=100)` | Materializa uma página em ordem crescente da chave. `None` inicia a leitura; depois passe a última chave recebida. |

### Transações e limites

Cada `executemany` usa um savepoint. Todos os parâmetros são validados antes
da primeira escrita. Sem transação externa, o lote é confirmado ao concluir;
com transação externa, o chamador continua responsável por `commit` ou
`rollback`. Erros comuns de parâmetros e constraints desfazem o lote inteiro,
incluindo efeitos de triggers. A instrução aceita comentários e CTEs compatíveis.
O authorizer do SQLite bloqueia DDL, comandos de transação/savepoint e outras
operações fora do DML. SELECT, RETURNING e múltiplas instruções são rejeitados.
Uma lista vazia valida a instrução e retorna zero.

Limites por chamada: **10.000 conjuntos de parâmetros, 100.000 células e
8 MiB somando texto, representação textual de Decimal e BLOB**. A conversão
dos parâmetros materializa uma cópia limitada do lote; divida entradas grandes.
As permissões continuam `--allow-db`, e também `--allow-io` para um arquivo.

`ON CONFLICT ROLLBACK`, `RAISE(ROLLBACK)`, interrupções e certos erros do SQLite
podem desfazer toda a transação externa. O savepoint não impede uma decisão do
motor nesse sentido. A API detecta o estado e informa
`SQLite rolled back the enclosing transaction`. Consulte `in_transaction()`
antes de decidir como recuperar. Não trate toda falha como se a transação
externa necessariamente continuasse aberta.

O retorno de `executemany` é o total direto do lote; `changes()` continua sendo
a contagem da última execução. Alterações indiretas de triggers não entram
nessa contagem. `last_insert_id()` e `changes()` podem refletir tentativas
posteriormente revertidas; não comprovam que os dados foram confirmados.

A conversão e as instruções SQLite agora usam o mesmo saldo de passos da VM.
Isso corrige uma escrita que podia persistir e só depois falhar na cobrança do
orçamento. O controle continua cooperativo, com verificação aproximadamente a
cada mil instruções SQLite e timeout de 10 s; não é um limite rígido de CPU,
memória ou I/O. A limpeza retira o callback de progresso antes de tentar rollback.

### Leitura limitada e paginação

`query_limited` e `one` deixam de materializar um resultado inteiro apenas
para obter poucas linhas. Isso não elimina o trabalho interno que um ORDER BY,
GROUP BY ou outra operação exige antes da primeira linha. Use `ORDER BY` quando
a ordem tiver significado. As linhas devolvidas ainda são listas em memória,
sujeitas aos limites de células e bytes de [SQLite](NATIVAS.md#astradb-e-sqlite).
Não há cursor persistente nesta etapa.

`page_after` usa `chave > ? ORDER BY chave LIMIT ?`. A chave deve ser única,
não nula, estável e de tipo inteiro ou texto; `None` é apenas o marcador para a
primeira página. Declare essas restrições no banco e use um índice compatível.
Passar a última chave lida evita depender de OFFSET, mas chamadas separadas
não criam um snapshot por conta própria. A aplicação deve controlar a
consistência quando há alterações concorrentes. Cada página segue os limites
SQLite de linhas, células e bytes.

### Atualização, exclusão e upsert em lotes

As quatro operações `insert_many`, `update_many`, `delete_many` e `upsert_many`
usam o mesmo núcleo `executemany`, seus limites e seu savepoint. O ORM valida
a lista e mapeia os parâmetros antes de iniciar a gravação do lote. O retorno
é a soma das contagens SQLite, não uma contagem de chaves distintas.

`upsert_many` exige que a chave de Table tenha uma restrição UNIQUE ou PRIMARY
KEY no banco. A operação usa `ON CONFLICT(chave) DO UPDATE`: atualiza os campos
mapeados, exceto a chave, e preserva colunas que não fazem parte da entidade.
Linhas novas recebem os defaults do esquema nessas colunas. Se a entidade só
tem a chave, conflitos usam `DO NOTHING`. Entradas repetidas são processadas
em ordem e podem alterar a mesma linha mais de uma vez. Restrições de outras
colunas continuam válidas; uma falha desfaz o lote segundo as regras acima.

Para identidade por chave, impeça nulos no esquema: UNIQUE nullable permite
várias linhas com NULL, e um upsert com chave None pode inserir outra linha.
A tentativa de INSERT também precisa satisfazer as restrições de colunas não
mapeadas; uma coluna NOT NULL sem DEFAULT pode causar erro antes do conflito,
mesmo quando a chave já existe. Essas regras seguem o SQLite.

`update_many` exige pelo menos um campo além da chave. Não insere chaves
ausentes. `delete_many` recebe as próprias chaves; valores inexistentes não
produzem alterações. A aplicação continua dona da transação externa.

Execute `astra run examples/data_order_bulk.astra --types --allow-db` para
ver as três operações e uma ordenação composta confrontada com SQL. O
[exemplo](../examples/data_order_bulk.astra) também verifica que o upsert
preserva uma coluna do banco não mapeada pela classe.

## AstraData: join em Rust e nulos

`from astra.data import join` mantém a assinatura e os argumentos nomeados.
A função delega o trabalho para `astradata.join`, o kernel nativo em Rust.
As duas versões usam índice por chave; o ganho buscado é reduzir interpretação
e alocações, sem alterar a ordem de complexidade do algoritmo anterior.

```astra
from astra.data import join
campos = ["Data", "IdTitulo", "IdDevedor"]
pares = join(pagamentos, acordos, campos, campos, how="left", limit=100000)
```

Nesse trecho, `pagamentos` e `acordos` são listas de dicionários já carregadas.
Passe um campo para chave simples ou lista/tupla de **1 a 8 campos** para chave
composta, com a mesma quantidade nos dois lados. As entradas também podem ser
tuplas de dicionários. Campos ausentes são erros, inclusive se a outra entrada
estiver vazia.

As chaves aceitam inteiros, booleanos e texto; qualquer componente `None`
impede a correspondência. `True`, `1` e `"1"` são distintos. Float e Decimal
não são chaves suportadas. Os modos são `inner` e `left`. Duplicatas produzem
todas as combinações, em ordem da esquerda e, para cada linha, em ordem da
direita. Uma linha sem correspondência recebe `right=None` em `left`.

Cada resultado contém `left` e `right` referindo-se aos dicionários originais;
não são cópias. Limites: **100.000 linhas por entrada, 100.000 pares de saída
e 8 MiB somando os textos das chaves de todas as linhas dos dois lados**.
`limit` pode reduzir a saída máxima; ultrapassá-lo gera erro, sem truncar
silenciosamente. Chaves repetidas também contam no limite de bytes. Os nomes
dos campos têm um teto separado de 8 MiB somando os seletores dos dois lados;
seu custo de consulta é cobrado por linha, antes de cada busca no dicionário.

### Ordenação por várias colunas

```astra
from astra.data import order_by
ordenadas = order_by(registros, ["carteira", "valor", "id"], descending=[False, True, False])
```

`order_by(rows, fields, descending=False)` usa o kernel `astradata.order_by`.
Passe um nome de campo ou uma lista/tupla de 1 a 8 nomes textuais. Um booleano
em `descending` vale para todos os campos; uma lista/tupla de booleanos define
uma direção por campo, com a mesma quantidade de elementos.

A precedência segue a ordem de `fields`. Empates em todos os campos preservam
a ordem original. None vem primeiro em ASC e por último em DESC. A função
retorna uma lista nova referindo-se aos dicionários originais; a ordem da
entrada não é alterada. Chaves de ordenação aceitam int, float, Decimal, str e
None, com famílias comparáveis por coluna. Campo ausente ou valores
incompatíveis geram ValueError.
São usadas as comparações padrão da Astra, sem collations SQL personalizadas.

Limites: 100.000 linhas em lista/tupla de dicionários, 8 campos, 8 MiB de
valores textuais selecionados e teto separado de 8 MiB para os seletores.
As referências às chaves ficam em uma arena plana durante a operação, sem
copiar os textos. Os passes estáveis vão do último campo ao primeiro. O
orçamento cobra leituras, ordenação e uma estimativa conservadora do trabalho
sobre texto antes de cada passe; erro de orçamento continua fatal. Isso não
define um limite estrito de CPU. Não há armazenamento colunar persistente
nessa arena temporária.

### Consultas em memória

| Operação | Tratamento de `None` |
|---|---|
| `count()` | Conta todas as linhas. |
| `count(campo)` | Conta valores não nulos. |
| `sum(campo)` | Ignora nulos; retorna `0` sem contribuições, preservando o contrato anterior. |
| `avg`, `min`, `max` | Ignoram nulos; retornam `None` sem contribuições. |
| `where campo == None` / `!= None` | Testa nulo / não nulo. |
| Comparações com valor não nulo | Uma linha cujo campo é `None` não passa, inclusive em `!=`. |
| `order by ... asc` / `desc` | Nulos primeiro / por último; ordem estável nos empates. |

Ao comparar somas sem contribuições com SQLite, use `COALESCE(SUM(campo), 0)`.
Campo ausente continua sendo erro, diferente de um campo presente com `None`.
Inteiros e floats preservam a comparação exata já implementada acima de `2^53`.
A ordenação rejeita mistura de Decimal e float com `ValueError`, inclusive
quando o primeiro elemento é inteiro; esse caso anteriormente podia causar
panic. `sorted()` continua rejeitando `None`.

Erros de dados em join, consulta e ordenação podem ser tratados como
`ValueError`. Limites de passos da VM continuam fatais e não podem ser
contornados por `try/except`.

## Compatibilidade, validação e próximos passos

O leitor continua aceitando imagens antigas. Novos nomes nativos exigem a VM
atualizada. `count(campo)` usa o identificador interno `count_nonnull` no plano
ASTC 9: uma VM antiga rejeita esse plano em vez de executar silenciosamente
`count()`. A emissão e a leitura do formato não foram renumeradas. Os nomes
`astradb` e `astradata` passam a ser reservados para os módulos nativos;
renomeie módulos locais homônimos.

O join agora aceita explicitamente listas/tuplas de dicionários, com limites
de entrada e bytes. O wrapper anterior iterava diretamente as entradas e não
impunha esses mesmos limites. Converta outros iteráveis em uma sequência
limitada antes da chamada.

Os testes confrontam resultados com SQLite, verificam nulos, duplicatas,
rollback, limites, imagens ASTC, coleta frequente e especialização ligada e
desligada. Consulte os [comandos, medições e limites da validação](../validation/data-db-batches/REVISAO.md).

AstraData ainda usa dicionários, sem armazenamento colunar tipado, Arrow,
Parquet ou janelas. AstraDB permanece síncrona e baseada em SQLite, sem pool,
cursor de longa duração ou driver nativo SQL Server/PostgreSQL/MySQL. A ponte
ODBC externa existente continua opcional. O [roadmap](ROADMAP.md) conserva
essas etapas como pendentes; os testes desta revisão não validam SQL Server
real nem uma carga de dez milhões de linhas.
