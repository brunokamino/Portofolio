# Índice das funções nativas

As funções abaixo seguem a tabela de símbolos da VM desta revisão. Use `import math` e depois `math.sqrt(9)`, por exemplo. Os módulos escritos em Astra, como `astraui`, ficam em capítulos próprios. Use [AstraUI](PROJETOS_UI.md) para os formulários. A função de baixo nível `tkinter.form` é interna ao adaptador.

## argparse

`argparse.flag` · `argparse.get`

## astranum

`astranum.add` · `astranum.array` · `astranum.divide` · `astranum.dot` · `astranum.dtype` · `astranum.get` · `astranum.matmul` · `astranum.multiply` · `astranum.nbytes` · `astranum.shape` · `astranum.subtract` · `astranum.sum` · `astranum.tolist` · `astranum.transpose` · `astranum.zeros`

## astradata

`astradata.join` · `astradata.order_by`

Os wrappers `astra.data.join` e `astra.data.order_by` preservam argumentos nomeados. [Contrato e limites](DADOS_BANCOS.md).

## astradb

Alias nativo de `sqlite3`, com as mesmas funções e conexões.

`astradb.begin` · `astradb.changes` · `astradb.close` · `astradb.commit` · `astradb.connect` · `astradb.execute` · `astradb.executemany` · `astradb.in_transaction` · `astradb.last_insert_id` · `astradb.query` · `astradb.query_limited` · `astradb.rollback` · `astradb.version`

## base64

`base64.decode` · `base64.encode`

## calendar

`calendar.days_in_month` · `calendar.isleap`

## csv

`csv.close` · `csv.count` · `csv.dumps` · `csv.loads` · `csv.open` · `csv.read_batch`

## datetime

`datetime.fromtimestamp` · `datetime.now`

## decimal

`decimal.Decimal` · `decimal.abs` · `decimal.round`

## hashlib

`hashlib.sha256` · `hashlib.sha256_file` · `hashlib.sha512`

## hmac

`hmac.sha256` · `hmac.verify_sha256`

## http

`http.get` · `http.post_json`

## io

`io.append_bytes` · `io.append_text` · `io.close` · `io.open_binary` · `io.open_lines` · `io.read_bytes` · `io.read_lines` · `io.read_text` · `io.write_bytes` · `io.write_text`

## ipaddress

`ipaddress.is_ipv4` · `ipaddress.is_ipv6` · `ipaddress.is_loopback` · `ipaddress.normalize`

## json

`json.dumps` · `json.loads`

## logging

`logging.info` · `logging.warning`

## math

`math.acos` · `math.asin` · `math.atan` · `math.atan2` · `math.ceil` · `math.copysign` · `math.cos` · `math.cosh` · `math.degrees` · `math.exp` · `math.expm1` · `math.fabs` · `math.factorial` · `math.floor` · `math.fmod` · `math.fsum` · `math.gcd` · `math.hypot` · `math.isclose` · `math.isfinite` · `math.isqrt` · `math.lcm` · `math.log` · `math.log10` · `math.log1p` · `math.log2` · `math.pow` · `math.prod` · `math.radians` · `math.sin` · `math.sinh` · `math.sqrt` · `math.tan` · `math.tanh` · `math.trunc`

## os

`os.getcwd` · `os.platform`

## pathlib

`pathlib.exists` · `pathlib.is_dir` · `pathlib.is_file` · `pathlib.join` · `pathlib.listdir` · `pathlib.makedirs` · `pathlib.mkdir` · `pathlib.name` · `pathlib.size`

## random

`random.choice` · `random.randint` · `random.random` · `random.randrange` · `random.seed` · `random.shuffle` · `random.uniform`

## re

`re.findall` · `re.search`

## secrets

`secrets.compare_digest` · `secrets.token_hex` · `secrets.token_urlsafe`

## sqlite3

`sqlite3.begin` · `sqlite3.changes` · `sqlite3.close` · `sqlite3.commit` · `sqlite3.connect` · `sqlite3.execute` · `sqlite3.executemany` · `sqlite3.in_transaction` · `sqlite3.last_insert_id` · `sqlite3.query` · `sqlite3.query_limited` · `sqlite3.rollback` · `sqlite3.version`

## statistics

`statistics.fmean` · `statistics.mean` · `statistics.median` · `statistics.median_high` · `statistics.median_low` · `statistics.pstdev` · `statistics.pvariance` · `statistics.stdev` · `statistics.variance`

## time

`time.monotonic` · `time.perf_counter` · `time.time`

## tkinter

`tkinter.button` · `tkinter.form`

## uuid

`uuid.uuid4`
