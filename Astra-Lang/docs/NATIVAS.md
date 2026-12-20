# Bibliotecas nativas de automação · Astra 0.12.0 em desenvolvimento

Revisão em 19/12/2026 às 15h35 de Brasília. A VM executa as funções em Rust sem chamar Python. O SQLite incorporado é escrito em C e acessado por rusqlite. Compilar a partir do código requer Cargo, compilador C compatível com o alvo e `cargo build --locked --release`. As versões verificadas ficam em [Cargo.lock](../Cargo.lock).

## Permissões

O comando `astra run arquivo.astra --types` habilita a checagem de tipos. Acrescente apenas os acessos necessários. `--allow-io` permite ler e escrever com a conta do processo. `--allow-db` permite abrir SQLite em memória. Para persistir, combine as duas opções. `--allow-net` habilita requisições de rede e pode acessar serviços internos. Use apenas programas, bancos, endereços e consultas de confiança. Não há isolamento de sistema operacional.

Cada VM admite até 32 leitores e conexões abertos em conjunto. Feche cada recurso explicitamente. A destruição da VM libera os restantes. Um identificador fechado perde a validade. `OSError`, `DatabaseError`, `NetworkError` e `OverflowError` podem ser tratados com `try/except`. A interrupção pelo orçamento de passos permanece fatal.

## Arquivos, caminhos e CSV

Execute com `--allow-io`. O exemplo cria ou substitui vendas.csv no diretório atual.

```astra
import io
import csv
import pathlib

io.write_text("vendas.csv", "001;19.90\n")
io.append_text("vendas.csv", "002;25.00\n")
r: reader = csv.open("vendas.csv", ";")
lote = csv.read_batch(r, 1000)
n = 0
while len(lote) > 0:
    n = n + len(lote)
    lote = csv.read_batch(r, 1000)
csv.close(r)
print(n, csv.count("vendas.csv", ";"), pathlib.is_file("vendas.csv"))
```

Resultado esperado `2 2 True`. Descarte cada lote antes de acumular o próximo. Guardar todas as listas elimina a economia de memória.

| Funções | Comportamento |
|---|---|
| `io.read_text(path)`, `io.write_text(path, text)`, `io.append_text(path, text)` | UTF-8. Escrita substitui o arquivo, anexação cria ou acrescenta. Ambas devolvem bytes escritos. |
| `io.open_lines(path)`, `io.read_lines(r, n)`, `io.close(r)` | Texto por linhas sem LF ou CRLF. Linha vazia resulta em string vazia. |
| `io.open_binary(path)`, `io.read_bytes(r, n)`, `io.close(r)` | Leitura binária por blocos de 1 a 65.536 bytes, sem decodificação UTF-8. EOF devolve bytes vazio. |
| `io.write_bytes(path, data)`, `io.append_bytes(path, data)` | Escreve até 65.536 bytes por chamada; substitui ou anexa, respectivamente. Retorna o número de bytes escritos. |
| `csv.loads(text)`, `csv.dumps(rows)` | Conversão em memória com vírgula. loads admite até um milhão de campos. |
| `csv.open(path, sep)`, `csv.read_batch(r, n)`, `csv.close(r)` | Linhas de texto com quantidade consistente de colunas. Preserva quebras de linha entre aspas. |
| `csv.count(path, sep)` | Conta registros sem manter a tabela. Inclui o cabeçalho, se houver. O separador é opcional em count e open, com vírgula por padrão. Use um byte diferente de aspas, CR ou LF. |
| `pathlib.size(path)`, `pathlib.is_file(path)`, `pathlib.is_dir(path)` | Tamanho em bytes e testes de arquivo ou diretório. |

A leitura integral, escrita, anexação por chamada e as conversões CSV usam 32 MiB por padrão. `--max-file-bytes N` aceita 1 a 268435456 bytes. O limite controla o conteúdo, não o consumo total de memória das listas. Os limites de concatenação, JSON e regex continuam independentes.

Os leitores por lotes não impõem limite ao tamanho total do arquivo. Cada linha ou registro admite 1 MiB incluindo separadores e terminadores. Um registro CSV aceita 65.536 campos. Peça 1 a 10.000 registros. Ao atingir 1 MiB de conteúdo ou 65.536 campos no lote, a VM finaliza o registro atual e devolve o lote. Continue até receber `[]`, mesmo após um lote curto. Erro de leitura invalida o leitor. Reabra para reprocessar. `--max-steps` também contabiliza bytes lidos.

### Arquivos binários (F30)

Exemplo de cópia por blocos, com arquivos de origem e destino distintos:

```astra
import io
r: reader = io.open_binary("origem.bin")
io.write_bytes("destino.bin", bytes([]))
bloco = io.read_bytes(r, 65536)
while len(bloco) > 0:
    io.append_bytes("destino.bin", bloco)
    bloco = io.read_bytes(r, 65536)
io.close(r)
```

As quatro funções exigem `--allow-io`. O leitor usa o limite global de 32 recursos.
O tamanho total do arquivo não está limitado; cada chamada tem teto fixo de 64 KiB,
independente de `--max-file-bytes`. O orçamento de passos cobra os bytes transferidos.
`read_bytes` retorna um valor do tipo `bytes`, inclusive para NUL e UTF-8 inválido,
e retorna vazio ao fim do arquivo. Erro de leitura invalida o recurso; parâmetros
inválidos ou tipo de leitor incorreto são rejeitados antes de avançar o arquivo.
Não misture os leitores de texto, CSV e binário. A representação atual de bytes
usa um objeto VM por sequência com valores inteiros por byte, não um buffer
compacto; mantenha apenas os blocos necessários. Escrita e anexação não são
atômicas e podem deixar resultado parcial se o sistema operacional falhar.
Não use o mesmo arquivo como origem e destino. A implementação não depende
de novas bibliotecas externas. Validação da nova etapa: [registro](../validation/f30-binary/REVISAO.md).

## Diretórios com pathlib

Use `--allow-io`. Exemplo para criar uma pasta de saída e listar seus itens.

```astra
import pathlib
destino = pathlib.join("relatorios", "dezembro")
pathlib.makedirs(destino)
print(pathlib.listdir(destino))
```

- `mkdir(path)` cria somente o último diretório e falha se já existir.
- `makedirs(path)` cria também os pais e aceita diretórios existentes.
  Rejeita caminho vazio ou com mais de 256 componentes. Pode deixar pais
  criados se uma etapa falhar. Ambas devolvem verdadeiro no sucesso.
- `listdir(path)` devolve os nomes imediatos, inclusive ocultos, ordenados
  por bytes UTF-8. Não percorre subpastas. Consome um passo por entrada
  mais o tamanho do nome em bytes. Falha sem devolver uma lista parcial
  se encontrar nome inválido em UTF-8, mais de 65.536 entradas ou mais
  de 1 MiB somando os nomes. A leitura não é um instantâneo atômico.

## AstraDB e SQLite

Veja o [guia de AstraData e AstraDB](DADOS_BANCOS.md) e o
[guia de MVC, DAO e consultas híbridas](MVC_DAO.md). `astradb` é um alias
nativo de `sqlite3`; ambos usam a mesma ponte Rust e o motor SQLite incorporado.

Execute com `--allow-db --types`. Para persistir, troque `:memory:` por um caminho e acrescente `--allow-io`. Use parâmetros para os valores.

```astra
import astradb as db
import decimal

c: connection = db.connect(":memory:")
db.execute(c, "CREATE TABLE vendas (id INTEGER PRIMARY KEY, valor TEXT)")
db.begin(c)
try:
    db.executemany(c, "INSERT INTO vendas(valor) VALUES (?)", [
        [decimal.Decimal("19.90")], [decimal.Decimal("20.10")]
    ])
    db.commit(c)
except DatabaseError:
    if db.in_transaction(c):
        db.rollback(c)
    raise DatabaseError("lote de vendas falhou")
print(db.query_limited(c, "SELECT valor FROM vendas WHERE id = ?", [1], 1))
db.close(c)
```

Saída esperada `[["19.90"]]`. A coluna TEXT preserva a representação decimal. Para agregações monetárias exatas no banco, prefira centavos inteiros. Afinidade numérica do SQLite pode converter texto para ponto flutuante.

- `connect(path)` abre ou cria. `close(c)` encerra. `version()` informa a versão do motor sem abrir conexão. Caminhos URI, ATTACH, DETACH e PRAGMAs solicitados pelo programa ficam bloqueados.
- `execute(c, sql, params)` aceita uma instrução sem linhas de retorno e devolve a contagem informada pelo SQLite. `query(c, sql, params)` aceita leitura e devolve lista de listas. Ambas admitem omitir a lista de parâmetros. `changes(c)` e `last_insert_id(c)` expõem a contagem da última alteração e o último identificador inserido.
- `executemany(c, sql, batches)` prepara uma única instrução DML e executa uma vez por lista de parâmetros. Valida todo o lote antes de escrever e usa savepoint. Retorna a soma das alterações diretas; `changes()` continua referente à última execução. Até 10.000 conjuntos, 100.000 células e 8 MiB de texto, Decimal textual e BLOB somados. SELECT, RETURNING, DDL, múltiplas instruções e controle de transação não são aceitos. Um lote vazio valida a instrução e retorna zero.
- `query_limited(c, sql, params, max_rows)` retorna até 1–10.000 linhas e para antes de solicitar outra. Lista de parâmetros e limite são obrigatórios. Materializa somente a página devolvida; operadores SQL como ordenação e agregação ainda podem exigir trabalho sobre mais linhas antes de produzir a primeira. Não mantém cursor aberto entre chamadas.
- `begin(c)`, `commit(c)` e `rollback(c)` controlam a transação. `in_transaction(c)` informa se ela está ativa. O lote participa de uma transação externa sem confirmá-la. Erros comuns de parâmetros e constraints desfazem apenas o lote. `ON CONFLICT ROLLBACK`, triggers com ROLLBACK e certos erros/interrupções do SQLite podem desfazer toda a transação; nesse caso o erro informa o estado perdido. Consulte `in_transaction` antes da recuperação.
- `None` corresponde a NULL, bool a 0 ou 1, int a INTEGER, float finito a REAL, str e Decimal a TEXT, bytes a BLOB. Na leitura, TEXT volta como str e INTEGER como int. Converta explicitamente quando necessário.
- Por consulta, até 10.000 linhas, 100.000 células, 100.000 bytes de BLOB retornados e 8 MiB para texto e parâmetros binários somados. O SQLite também limita a linha a 8 MiB. Use paginação com ordenação estável. Espera de bloqueio de 2 s e interrupção cooperativa após 10 s, verificada a cada mil instruções SQLite. Não é um limite rígido de CPU ou memória.
- Conversão e instruções SQLite compartilham o orçamento da VM. O saldo é atualizado antes de escrever, corrigindo a cobrança tardia que podia falhar após uma escrita já persistida. `changes()` e `last_insert_id()` não comprovam commit e podem refletir tentativas revertidas. As APIs novas exigem a VM atualizada; o formato ASTC permanece 9.

## Rede

`http.get(url)` e `http.post_json(url, texto_json)` retornam um dicionário com `status` inteiro e `body` UTF-8, inclusive para respostas 4xx e 5xx. POST valida o JSON. Use `--allow-net`. HTTPS com rustls, HTTP simples só para 127.0.0.1 e [::1], sem credenciais na URL, redirecionamentos automáticos ou proxy. Tempo global configurado em 10 s. Resposta até 1 MiB. Exemplo para um serviço local existente.

```astra
import http
import json

resposta = http.post_json("http://127.0.0.1:8080/vendas", json.dumps({"id": 1}))
print(resposta["status"], resposta["body"])
```

`ipaddress.is_ipv4(s)` e `is_ipv6(s)` testam texto. `normalize(s)` devolve a forma canônica e `is_loopback(s)` identifica retorno local. As duas últimas exigem endereço válido.

## Tipos e utilitários

Veja [nativas29.astra](../examples/nativas29.astra). O parser aceita até oito níveis de tipos parametrizados. `list[T]`, `tuple[T]` e `set[T]` são homogêneos. `dict[K,V]` aceita chaves int, bool, str, None ou Any. `Optional[T]` aceita T ou None e `Union[A,B]` aceita qualquer uma das duas alternativas. A VM verifica nos pontos de checagem com `--types`. Mutações por aliases não recebem vigilância contínua.

| Módulo | API e limites |
|---|---|
| decimal | `Decimal(str)` ou `Decimal(int)` cria decimal de precisão limitada, com coeficiente de 96 bits e escala de 0 a 28. Aceita +, −, *, / e comparações com Decimal ou int. A divisão pode arredondar. `abs(x)` e `round(x, casas)` usam Decimal, com empate para o par. Evite mistura com float. |
| calendar | `isleap(ano)` e `days_in_month(ano, mês)` usam ano de 32 bits e mês de 1 a 12. |
| hashlib | `sha256(texto)`, `sha512(texto)` e `sha256_file(path)` devolvem hexadecimal minúsculo. O último exige --allow-io e processa blocos de 64 KiB. |
| hmac | `sha256(chave, texto)` produz um código de autenticação hexadecimal. `verify_sha256(chave, texto, tag)` usa a verificação da biblioteca e devolve bool. |
| secrets | `token_hex(n)` e `token_urlsafe(n)` usam 1 a 4.096 bytes aleatórios do sistema. `compare_digest(a,b)` compara bytes UTF-8 com subtle, com comprimento observável. |
| base64 | `encode(texto)` e `decode(texto)` convertem UTF-8 e Base64 padrão. A codificação é reversível e não oferece sigilo. |
| uuid | `uuid4()` devolve identificador aleatório de versão 4 em formato textual. |

Hashes simples não servem para armazenar senhas. Não grave segredos em código, argumentos da CLI ou logs. A versão atual não implementa cofre de credenciais.

## Referências de implementação

[BufRead](https://doc.rust-lang.org/std/io/trait.BufRead.html) · [csv](https://docs.rs/csv/latest/csv/struct.Reader.html) · [rusqlite](https://docs.rs/rusqlite/latest/rusqlite/struct.Connection.html) · [ureq](https://docs.rs/ureq/latest/ureq/) · [rust_decimal](https://docs.rs/rust_decimal/latest/rust_decimal/) · [time](https://docs.rs/time/latest/time/) · [sha2](https://docs.rs/sha2/latest/sha2/) · [hmac](https://docs.rs/hmac/latest/hmac/) · [getrandom](https://docs.rs/getrandom/latest/getrandom/) · [subtle](https://docs.rs/subtle/latest/subtle/trait.ConstantTimeEq.html) · [base64](https://docs.rs/base64/latest/base64/).
