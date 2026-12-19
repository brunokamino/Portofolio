# Orientação a objetos e dados · F32

Este recorte da Astra 0.12.0 gera ASTC 8. Recompile o fonte de aplicações novas e use a VM da mesma branch. O leitor continua aceitando ASTC 1 a 7. As anotações de tipos, inclusive T, exigem `--types` para checagem na execução.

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
- `Table(c, classe, tabela, chave)` usa nomes simples ASCII e uma chave única definida no banco. `insert`, `update` e `delete` devolvem a contagem do SQLite. A atualização grava todos os campos exceto a chave. `find` retorna uma instância ou None e rejeita resultados duplicados.
- `where(campo, operador, valor, limit=100)` gera uma consulta com projeção, filtro, ordenação por chave e limite. Permite =, !=, <, <=, > e >=. None com = e != gera IS NULL e IS NOT NULL. Os valores usam parâmetros. Selecione a chave e o esquema no código confiável. Não há migrações, rastreamento de mudanças, relações automáticas, tradução de AST arbitrária ou suporte a SQL Server.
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

`class D(B, C)` aceita até 32 bases diretas. A linearização C3 rejeita bases repetidas ou ordens contraditórias. Um método herdado sem redefinição não toma a precedência de uma definição mais específica. `super()` mantém a base primária lexical, sem despacho cooperativo por toda a ordem C3. Somente um inicializador é chamado automaticamente.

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

O construtor liga T ao primeiro argumento anotado com T. O vínculo é por instância. As checagens usam o tipo externo, inclusive em listas, ou a classe concreta. Acesso direto a um campo sem setter não passa por uma assinatura. Use propriedades para impor invariantes. Não há múltiplos parâmetros de tipo ou especialização de máquina por tipo.

`@overload` escolhe entre métodos de instância com os mesmos parâmetros e tipos concretos diferentes. Use de um a oito argumentos além do receptor, sem valores padrão, até 32 variantes. Tipos aceitos incluem int, float, bool, str, bytes, list e dict. Não combine com outros decoradores. A ausência de variante compatível gera TypeError.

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

`join` indexa a direita por uma chave de dicionário e mantém a ordem das entradas. Cada resultado tem left e right com referências às linhas de origem. Chaves None não casam. Uma linha sem par recebe right igual a None no modo left e é omitida no modo inner. Duplicatas produzem todas as combinações. O limite padrão e máximo é 100 mil pares. Faça a junção no banco quando a entrada não couber em memória.
