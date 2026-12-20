# Orientação a objetos e dados · F32

Este recorte da Astra 0.12.0 gera ASTC 9. Recompile o fonte de aplicações novas e use a VM da mesma branch. O leitor continua aceitando ASTC 1 a 8. As anotações de tipos, inclusive T, exigem `--types` para checagem na execução.

[Exemplos de herança, troca de métodos e ações em janelas](METODOS_E_JANELAS.md)

## Do objeto ao SQLite

Execute `astra run examples/contas32.astra --types --allow-db` com a CLI da branch. O exemplo usa um banco em memória. A aplicação define o esquema, controla as transações e fecha a conexão.

```astra
from astra.orm import Table
import sqlite3 as db

@dataclass
class Conta:
    id: int
    nome: str

c = db.connect(":memory:")
db.execute(c, "CREATE TABLE contas (id INTEGER PRIMARY KEY, nome TEXT)")
t = Table(c, Conta, "contas", "id")
t.insert(Conta(7, "ADM"))
print(t.find(7).nome)
print(inspect_class(Conta)["fields"])
db.close(c)
```

- `@dataclass` gera `__init__`, `to_record()` e a fábrica `from_row(row)` na ordem de declaração. Aceita 1 a 128 campos anotados e valores padrão escalares no fim. Só entram os campos declarados nessa classe. Não há inicialização automática da base, igualdade estrutural ou imutabilidade. Para exportar com astra.objects, declare também `implements Record`.
- `Table(c, classe, tabela, chave)` usa nomes simples ASCII e uma chave única definida no banco. `insert`, `update` e `delete` devolvem a contagem do SQLite. `insert_many(objects)` recebe até 10.000 entidades, valida o lote e usa `executemany` nativo; células e bytes têm limites adicionais. A atualização grava todos os campos exceto a chave. `find` retorna uma instância ou None e rejeita resultados duplicados.
- `where(campo, operador, valor, limit=100)` gera uma consulta com projeção, filtro, ordenação por chave e limite. Permite =, !=, <, <=, > e >=. None com = e != gera IS NULL e IS NOT NULL. Os valores usam parâmetros. Selecione a chave e o esquema no código confiável. As migrações são explícitas, descritas abaixo; não há rastreamento de mudanças, relações automáticas, tradução de AST arbitrária ou driver SQL Server na VM.
- `page_after(after, limit=100)` lê em ordem crescente de uma chave única, não nula e estável. Use `None` na primeira página e a última chave inteira/textual nas seguintes. O SQL usa comparação parametrizada e LIMIT, sem OFFSET. Chamadas separadas não garantem snapshot; a aplicação controla a transação. [Exemplo e contratos](DADOS_BANCOS.md).
- `update_many(objects)`, `delete_many(keys)` e `upsert_many(objects)` completam as operações em lote. Usam parâmetros e o mesmo savepoint de `executemany`. Update não insere chaves ausentes; upsert exige UNIQUE/PRIMARY KEY real e preserva as colunas não mapeadas. Os limites de 10 mil itens, células e bytes continuam em vigor. [Exemplo de lotes e ordenação](../examples/data_order_bulk.astra).
- Os limites SQLite de 10 mil linhas e 100 mil células continuam em vigor. O ORM é síncrono e materializa a página. Não use esta versão para executar gravações de produção sem testes e transações adequadas.

## Classes, métodos e contratos

```astra
@abstract
class Base:
    protected valor

    @abstractmethod
    def total(self):
        pass

    @protected
    def ler(self):
        return self.valor

@final
class Conta(Base):
    def __init__(self, valor):
        self.valor = valor

    @final
    def total(self):
        return self.ler()

print(Conta(50).total())
```

Uma classe marcada com `@abstract` ou com métodos abstratos pendentes não pode ser instanciada. O corpo de `@abstractmethod` deve conter somente pass. Um contrato de interface continua sendo a forma de exigir uma assinatura detalhada. `@final` impede extensão da classe ou sobrescrita do método. Campos e métodos protegidos usam nomes internos compartilhados pela hierarquia. Como nos membros privados, isso organiza o acesso lexical e não cria uma fronteira de segurança.

`class D(B, C)` aceita até 32 bases diretas. A linearização C3 rejeita bases repetidas ou ordens contraditórias. Um método herdado sem redefinição não toma a precedência de uma definição mais específica. `super()` segue a próxima implementação na ordem C3 do receptor em chamadas diretas dentro de métodos. Somente um inicializador é chamado automaticamente.

```astra
class Box[T]:
    def __init__(self, x: T):
        self.x = x

    def put(self, x: T):
        self.x = x

    def get(self) -> T:
        return self.x

a = Box(1)
a.put(2)
print(a.get())
```

O construtor liga T ao primeiro argumento anotado com T. O vínculo é por instância. As checagens usam o tipo externo, inclusive em listas, ou a classe concreta. Acesso direto a um campo sem setter não passa por uma assinatura. Use propriedades para impor invariantes. A sintaxe `class Pair[K, V]` admite até oito parâmetros distintos. Cada um precisa aparecer como tipo de argumento de __init__. Não há especialização de máquina por tipo.

`@overload` escolhe entre métodos de instância com parâmetros de nomes compatíveis, com tipos concretos ou quantidades diferentes. Use de um a oito argumentos além do receptor, sem valores padrão, até 32 variantes. Tipos aceitos incluem int, float, bool, str, bytes, list e dict. Omitir um argumento final equivale a passar None no despachante. Não combine com outros decoradores. A ausência de variante compatível gera TypeError.

Os operadores binários usam o método da instância à esquerda, com dois parâmetros incluindo self. Os nomes aceitos são `__add__`, `__sub__`, `__mul__`, `__truediv__`, `__floordiv__`, `__mod__`, `__pow__`, `__eq__`, `__ne__`, `__lt__`, `__le__`, `__gt__` e `__ge__`. Implemente igualdade e desigualdade separadamente. Não há operadores refletidos.

`inspect_class(C)` ou `inspect_class(obj)` devolve um dicionário com name, methods, properties, fields, bases (ordem linearizada sem a própria classe), abstract, final e generic. Os dados são cópias. A função não executa getters.

## Junções em memória

```astra
from astra.data import join
a = [{"id":1}, {"id":2}]
b = [{"k":1}, {"k":1}]
pares = join(a, b, "id", "k", "left")
print(len(pares))
```

`join` usa o kernel Rust de `astradata.join`, mantendo os argumentos nomeados
do wrapper. Indexa a direita e mantém a ordem das entradas. Cada resultado
tem left e right com referências às linhas de origem. Uma chave pode ser um
campo ou uma lista/tupla de 1 a 8 campos para uma chave composta. Qualquer
componente None impede correspondência. Uma linha sem par recebe right igual
a None no modo left e é omitida no modo inner. Duplicatas produzem todas as
combinações. Booleano, inteiro e texto são distintos; Float e Decimal não são
chaves. As entradas são listas/tuplas de dicionários, até 100 mil linhas cada.
O limite padrão e máximo é 100 mil pares; os textos das chaves têm teto agregado
de 8 MiB. Erros de esquema ou excesso geram ValueError, sem truncamento.
[Limites, orçamento e exemplo composto](DADOS_BANCOS.md#astradata-join-em-rust-e-nulos).
Faça a junção no banco quando a entrada não couber em memória.

`astra.data.order_by(rows, fields, descending=False)` ordena por 1 a 8 campos
em ordem de prioridade, com direções individuais, nulos e empates estáveis.
Retorna referências às linhas em uma lista nova. [Contrato e orçamento](DADOS_BANCOS.md#ordenação-por-várias-colunas).

## Integração de classes com consultas

```astra
from astra.orm import Column
filtros = [Column("owner") == 10, Column("id") > 1]
linhas = children.select(filtros, 50)
plano = children.plan(filtros, 50)
```

No exemplo, children é uma Table com os campos owner e id. Cada comparação
produz uma condição, sem executar SQL. A lista é combinada com AND. O plano
contém a instrução e seus parâmetros em separado. Use uma comparação por item,
com a coluna à esquerda. Não use comparações encadeadas ou and da linguagem.
A tradução cobre esses filtros e não expressões arbitrárias. Para relações,
use `parents.has_many(p, children, "owner")` e
`children.belongs_to(c, "owner", parents)`. O vínculo é explícito e a primeira
chamada traz no máximo uma página. Nenhuma consulta ocorre ao ler um atributo.

`migrate(c, 1, ["CREATE TABLE ..."])` recebe instruções SQL escritas pelo
desenvolvedor, uma por elemento. Use uma conexão sem transação em andamento.
Versões inteiras positivas são aplicadas em ordem. A função devolve True
quando grava a versão e False se ela já foi atingida. Falhas SQLite provocam
rollback. Não use comandos externos, não edite versões aplicadas e mantenha
backup antes de qualquer mudança real. Não há geração de diff de esquema.
Espaços, tabs e quebras de linha entre o verbo e o restante do SQL são aceitos.

## Reflexão e metaclasse

`inspect_class(obj)["bindings"]` oferece métodos públicos vinculados à instância.
A criação de `class Fatura(metaclass=Registro)` chama `Registro.prepare(cls)`
uma vez antes de publicar o nome. Defina prepare como método estático. O
gancho permite registro e validação. O retorno é ignorado, sem substituição
do tipo ou controle de alocação como em uma metaclasse completa de Python.

## SQL Server com ferramenta externa opcional

A CLI não incorpora um driver ODBC. Em um ambiente local com Python, pyodbc,
driver ODBC e acesso autorizado, configure ASTRA_ODBC fora do fonte para
uma conexão de leitura. Não inclua credenciais no plano. Use o primeiro campo
como chave de ordenação única e reserve stdout para o JSON.

```astra
import json
from astra.orm import sqlserver_request
from astra.orm import Column
plano = sqlserver_request("dbo", "Pagos", ["Id", "Valor"], [Column("Valor") > 1000], 100)
print(json.dumps(plano))
```

Salve como consulta.astra e confira o SQL sem conexão com
`astra run consulta.astra | python tools/astra_odbc.py --check`.
Troque --check por --allow-db somente para executar em banco autorizado.
O utilitário externo aceita um plano JSON de até 1 MiB e produz uma linha
JSON por registro, com Decimal e datas em texto. Use apenas planos confiáveis.
A permissão se aplica ao processo Python. Ele não herda o isolamento da VM.
Os testes automatizados verificam a tradução, sem validar um servidor remoto.
