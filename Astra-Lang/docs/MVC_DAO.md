# MVC, DAO e consultas híbridas na Astra

Execute na raiz de Astra-Lang com a CLI desta branch.

```sh
astra run examples/pagamentos32.astra --types --allow-db
```

O exemplo cria um banco SQLite em memória com quatro pagamentos fictícios.
Os valores são centavos. A saída traz carteira, valor e número de pagamentos,
depois o número de carteiras e o primeiro dos objetos da carteira ADM em ordem de valor.

```text
ADM 20000 2
BPG 8000 1
2
ADM 5000
```

## Herança entre módulos

Use `from modulo import Classe as Base` antes de `class Filha(Base):`.
O mesmo vale para contratos em `implements`. A resolução ocorre na compilação
para importações diretas no topo do módulo. A inicialização continua sob demanda.
Use uma classe-base, quantas interfaces forem necessárias e dependências sem
ciclos entre as bases. Evite reatribuir os nomes de tipos importados. Não há
resolução de bases por expressão, reexportação indireta ou herança múltipla.
A CLI incorpora os fontes de `astra.mvc`, `astra.objects` e `astra.dao` e prioriza esses nomes
sobre arquivos locais. Clientes Rust que chamam compile_mode diretamente devem
fornecer os módulos no mapa de fontes. O ASTC já contém os módulos usados.

## MVC sem dependência gráfica

- `Model.load(self, request)` recebe um critério e retorna os dados.
- `View.render(self, data)` formata os dados e decide o retorno.
- `Controller(model, view).handle(request)` exige implementações nominais dos
  dois contratos, chama o modelo uma vez e entrega o resultado à visualização.
  Uma falha do modelo interrompe o fluxo antes da apresentação.

No exemplo, Pagamentos implementa Model e estende SQLiteDAO. Para regras mais
complexas, injete o DAO em um modelo separado. Assim a tela e os testes não
precisam conhecer o banco. Também é possível implementar uma visualização que
devolve uma string em vez de imprimir. Nenhuma janela é aberta pelo controlador.

## DAO com conexão compartilhada

`SQLiteDAO(c)` recebe uma conexão existente. Quem abre a conexão decide quando
usar `begin`, `commit`, `rollback` e `close`. Vários DAOs podem participar da
mesma transação. Use `--allow-db` e também `--allow-io` para bancos em disco.

| Método | Resultado |
|---|---|
| execute(sql, params) | Número de alterações informado pelo SQLite |
| executemany(sql, batches) | Soma das alterações de um lote nativo, com savepoint e parâmetros validados antes da escrita |
| in_transaction() | Estado da transação da conexão compartilhada |
| rows(sql, params) | Lista de linhas posicionais |
| one(sql, params) | Lê no máximo duas linhas: uma linha, None quando vazia ou ValueError se houver mais de uma |
| objects(sql, params, factory) | Uma chamada de factory por linha, recebendo a linha inteira |
| records(sql, params, columns) | Lista de dicionários com os nomes indicados em ordem |

Passe uma lista vazia quando a instrução não tiver parâmetros. Use marcadores
`?` para valores. Defina nomes de tabelas e colunas no código. Os nomes
de records são chaves de saída, nunca fragmentos de SQL. Precisam ser strings
não vazias e únicas. A largura só pode ser verificada quando há linhas.
NULL vira None. Uma linha [None] é diferente da ausência de linha.
`executemany` mantém os [limites e as regras de rollback de AstraDB](DADOS_BANCOS.md#transações-e-limites).
Um erro comum de unicidade desfaz o lote sem confirmar ou descartar as escritas
anteriores do chamador. Certos erros do SQLite podem desfazer a transação toda;
use `in_transaction()` para orientar a recuperação.

## Objetos como registros de consulta

Implemente `Record` de `astra.objects` com um método `to_record(self)`
que escolha os campos exportados. Nenhum campo é inspecionado implicitamente.
`as_dict(obj)` devolve o dicionário fornecido pelo método, sem copiá-lo.
`records(items)` produz uma lista desses dicionários para a consulta em memória.

```astra
import astra.objects as objects
from astra.objects import Record

class Item implements Record:
    def __init__(self, data):
        self.valor = data["valor"]
    def to_record(self):
        return {"valor": self.valor}

item = Item({"valor": 500})
print(objects.dumps(item))
copia = objects.clone_record(item)
```

`loads(text, factory)` exige um objeto JSON e uma fábrica confiável que receba
o dicionário e devolva um Record. A aplicação deve validar os campos de entrada
antes de persistir dados. `clone_record` reconstrói a classe original via JSON,
portanto exige um construtor compatível e só preserva os dados exportados.
Ciclos, referências compartilhadas e tipos especiais não são preservados.
Os limites do módulo json se aplicam. Não há cópia genérica da memória da VM.

## Onde executar cada operação

Prefira filtrar, juntar, deduplicar e agregar grandes volumes no banco.
A ponte SQLite admite no máximo 10.000 linhas e 100.000 células por resultado,
além dos limites de bytes. O DAO materializa as linhas. `one` usa a leitura
nativa limitada a duas linhas para detectar duplicidade sem carregar todo o
resultado. Para lotes, `Table.page_after(ultima_chave, tamanho)` oferece
paginação por chave única, não nula e estável. Cuide da consistência entre
leituras; cada chamada devolve uma página em memória, sem cursor persistente.

Para o mesmo relatório do exemplo, é possível trazer somente os grupos.

```astra
sql = "SELECT carteira, SUM(valor), COUNT(*) FROM pagos WHERE valor >= ? AND valor > 0 GROUP BY carteira ORDER BY SUM(valor) DESC"
resumo = dao.records(sql, [100], ["carteira", "total", "quantidade"])
```

Use as expressões da Astra em lotes pequenos já carregados, por exemplo quando
uma mesma base alimenta várias visualizações. Use objects quando cada linha
precisa de comportamento próprio. A consulta em memória trabalha com
dicionários. Não há tradução automática de predicados, carregamento tardio
ou rastreamento de alterações. Compare filtros de nulos, ordenação com empates
e precisão dos valores antes de mover uma regra entre os dois ambientes.

## Validação

Rode `cargo test --locked -p astra --test f32_patterns --test data_db_integration --test f35_database --test f36_data` e
`python tools/release_check.py`. A suíte cobre ASTC, coleta frequente,
especialização ligada e desligada e a execução do exemplo pelo CLI.
