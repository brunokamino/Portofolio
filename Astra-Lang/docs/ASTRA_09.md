# Astra 0.9 · Coleções, objetos e análise de dados

Execute os exemplos com `astra run examples/relatorio09.astra`. Os valores monetários deste exemplo estão em centavos.

## Relatório em memória

```python
# Valores inteiros em centavos.
pagamentos = [
    {"carteira": "ADM", "valor": 15000},
    {"carteira": "BPG", "valor": 8000},
    {"carteira": "ADM", "valor": 5000},
    {"carteira": "BPG", "valor": 0},
]

resumo =
    from pagamentos
    where valor > 0
    group by carteira
    order by total desc
    select
        carteira,
        sum(valor) as total,
        count() as quantidade,
        avg(valor) as media

for linha in resumo:
    print(linha["carteira"], linha["total"], linha["quantidade"])

totais = {r["carteira"]: r["total"] for r in resumo}
for nome, valor in totais.items():
    if nome in ["ADM", "BPG"]:
        print(f"{nome} = {valor} centavos")

print(sorted(totais.values()) .* 2)
```

A saída começa com `ADM 20000 2` e `BPG 8000 1`. O filtro exclui o pagamento zero antes da contagem. A consulta lê uma lista de dicionários, aceita uma comparação em `where`, uma chave de agrupamento e uma ordenação estável por coluna projetada ou apelido (`asc` ou `desc`). Agregações disponíveis incluem `count()`, `count(campo)`, `sum`, `avg`, `min` e `max`. Essa sintaxe não conecta ao banco nem inclui joins ou predicados compostos. Use [AstraDB e astra.data.join](DADOS_BANCOS.md) para essas operações. Limites de 100 mil linhas, 256 campos e um milhão de células de saída.

Na revisão F35/F36, `count()` conta linhas e `count(campo)` conta valores não
nulos. As demais agregações ignoram `None`. Sem contribuições, `sum` retorna
zero e `avg`, `min` e `max` retornam `None`. Para confrontar a soma com SQLite,
use `COALESCE(SUM(campo), 0)`. Campos ausentes continuam sendo erros.

`where campo == None` e `!= None` testam nulo e não nulo. Comparações com um
valor não nulo excluem linhas com `None`, inclusive em `!=`. Na ordenação,
nulos ficam primeiro em `asc` e por último em `desc`; empates mantêm a ordem
original. `sorted()` continua rejeitando `None`. Misturar Decimal e float na
ordenação gera `ValueError`, sem panic, e a comparação exata entre inteiros e
floats acima de `2^53` é preservada. Erros de dados de consulta e ordenação são
recuperáveis como `ValueError`; limite de passos da VM continua fatal.

`count(campo)` requer a VM atualizada e usa o tipo interno `count_nonnull` no
plano ASTC 9, para uma VM antiga rejeitá-lo em vez de confundi-lo com `count()`.

Para ordenação por várias colunas, use `astra.data.order_by(rows, fields,
descending=False)`. Ela aceita até oito campos e direções individuais,
preserva empates e mantém as referências às linhas. Essa API é separada do
`order by` de uma coluna da sintaxe de consulta. [Uso e limites](DADOS_BANCOS.md#ordenação-por-várias-colunas).

Os operadores `.+`, `.-`, `.*` e `./` calculam elemento a elemento em listas numéricas do mesmo tamanho. Um escalar pode ocupar qualquer lado. Por exemplo, `10 .- [1, 3]` produz `[9, 7]`. Essas operações não exigem SIMD.

## Coleções

```python
d = dict(zip(["ADM", "BPG"], [3, 7]))
d.setdefault("Outras", 0)
copia = d.copy()
copia.update({"ADM": 5})
del copia["Outras"]
ativos = {k: v for k, v in copia.items() if v > 0}
valores = {v for k, v in ativos.items()}
a, b = 1, 2
a, b = b, a
print(a, b, sum(valores), "ADM" in ativos)
```

| Chamada | Efeito |
|---|---|
| `dict()`, `dict(pares)`, `dict.fromkeys(chaves, valor)` | Cria um mapa vazio, a partir de pares ou com um valor comum. |
| `d.items()`, `d.copy()` | Lista de pares ou cópia superficial. |
| `d.update(outro)`, `d.setdefault(k, padrão)` | Mescla o mapa ou insere o padrão se a chave faltar e devolve o valor. |
| `d.pop(k, padrão)`, `d.popitem()`, `d.clear()` | Remove uma chave, remove um par ou esvazia o mapa. |
| `sum(seq, início)`, `min(seq)`, `max(seq)` | Soma com início opcional ou extremos. Os extremos também aceitam vários argumentos. |
| `sorted(seq, True)`, `enumerate(seq, início)`, `zip(a, b)` | Ordem decrescente se o segundo argumento for verdadeiro, pares com índice ou pares até a menor sequência. |

`in` e `not in` testam chaves, elementos, inteiros em intervalos ou trechos de texto. O desempacotamento exige a quantidade exata de valores. `zip` e `enumerate` materializam listas de tuplas. Use sequências concretas, com até 100 mil elementos nas operações limitadas.

## Herança e validação

```python
class Conta:
    def __init__(self, saldo):
        self.saldo = saldo

    @staticmethod
    def valido(valor):
        return valor > 0

    def pagar(self, valor):
        if not self.valido(valor):
            raise ValueError("Valor inválido")
        self.saldo -= valor
        return self.saldo

class ContaComTaxa(Conta):
    def pagar(self, valor):
        return super().pagar(valor + 2)

conta = ContaComTaxa(500)
print(type_name(conta), isinstance(conta, Conta))
print(conta.pagar(100))
print(issubclass(ContaComTaxa, Conta), Conta.valido(5))
```

O saldo final é 398. A chamada `super().pagar(...)` começa na classe mãe da classe que definiu o método. Em métodos de instância também é possível chamar `super().__init__(...)`. Métodos estáticos são herdados e acessíveis pela instância ou pela classe, sem receber `self`. O inicializador exige instância. `isinstance` e `issubclass` percorrem a cadeia de herança simples. `type_name` devolve o nome do tipo.

## Recuperação e paralelismo

```python
import json

dados = attempt json.loads("inválido")
    fallback [2, 4, 6, 8]

def quadrado(n):
    return n * n

parallel for valor in dados:
    print(quadrado(valor))
```

`attempt ... fallback` recupera exceções explícitas e falhas diretas de `json.loads`, `csv.loads` e `io.read_text` autorizado no mesmo quadro de execução. Erros aritméticos, permissões negadas e limites continuam fatais.

Use `parallel for` no módulo principal com itens escalares. Até quatro trabalhadores executam VMs isoladas com cópias de globais escalares, funções, classes e importações nativas. Coleções globais não são compartilhadas. Arquivos e interface gráfica ficam desativados nos trabalhadores. A saída preserva a ordem de entrada (4, 16, 36 e 64), com até 1 MiB por trabalhador. O orçamento de passos é dividido e o limite de objetos vale por trabalhador. Meça o custo de criar as VMs antes de escolher a versão paralela.

[Revisão e medições](REVISAO_09.md)
