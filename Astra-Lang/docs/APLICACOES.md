# Do pedido à consulta e à API

[Início](../README.md) · [Medições](DESEMPENHO_JIT.md) · [Próximas etapas](PLANO_VM.md)

Um pedido contém três unidades de R$ 12,90. O objeto calcula o total, o banco guarda 3.870 centavos e uma API pode devolver o pedido em JSON. As três partes são independentes. Dá para testar as duas primeiras sem rede.

## 1. O objeto mantém os dados e a regra

```astra
class Pedido:
    def __init__(self, quantidade, preco):
        self.quantidade = quantidade
        self.preco = preco

    def total(self):
        return self.quantidade * self.preco

pedido = Pedido(3, 1290)
print(pedido.total())
```

A saída é `3870`. Os argumentos de `__init__` viram campos da instância. A chamada `pedido.total()` resolve o método na classe e passa a instância como `self`. A sintaxe desse trecho também funciona em Python.

Uma subclasse pode redefinir `total`. A VM guarda as últimas resoluções por classe, verifica se um campo ocultou o método e mantém o caminho comum para propriedades. As otimizações de leitura e atualização aceitam apenas sequências de bytecode reconhecidas. O método acima lê dois campos e não é o mesmo caso do contador usado no benchmark.

| Necessidade | Recurso | Limite relevante |
| --- | --- | --- |
| Reutilizar comportamento | Herança, `super()` e ordem C3 | Até 32 bases diretas |
| Estabelecer contratos | Interfaces, `implements`, `@abstract`, `@abstractmethod` e `@final` | Classes abstratas pendentes não podem ser instanciadas |
| Converter dados em objetos | `@dataclass`, `to_record()` e `from_row()` | A ordem dos campos declarados importa. Não há igualdade estrutural automática |
| Entender uma classe | `inspect_class(Pedido)` | Retorna cópias dos metadados sem executar getters |

Veja [classes, interfaces e consultas](OBJETOS32.md) e [métodos acionados pela interface gráfica](METODOS_E_JANELAS.md).

## 2. O SQLite guarda o total

Execute o [programa completo](../examples/pedido_jit.astra) a partir de `Astra-Lang`.

```bash
astra run examples/pedido_jit.astra --allow-db
```

O exemplo abre SQLite em memória, cria a tabela e fecha a conexão em `finally`. Os valores são enviados separadamente da instrução SQL. O primeiro índice seleciona a primeira linha e o segundo, a primeira coluna.

```astra
db.execute(c, "INSERT INTO pedidos VALUES (?, ?)", [7, pedido.total()])
linhas = db.query(c, "SELECT centavos FROM pedidos WHERE id = ?", [7])
print(linhas[0][0])
```

Para persistir, troque `:memory:` por um caminho e acrescente `--allow-io`. A criação da tabela e a inserção com chave fixa precisam ser adaptadas para execuções repetidas. Agrupe gravações relacionadas em `db.begin(c)`, `db.commit(c)` e `db.rollback(c)`. Uma consulta materializa até 10 mil linhas e 100 mil células. Para lotes maiores, ordene por chave única e pagine.

O [exemplo com ORM](../examples/contas32.astra) usa `Table` para mapear registros em objetos. O [guia de MVC e DAO](MVC_DAO.md) separa regras de negócio do acesso a dados.

### SQL Server

A Astra cria um plano de leitura com `sqlserver_request`. O [adaptador ODBC](../tools/astra_odbc.py) roda em um processo Python separado. Para inspecionar o SQL do [exemplo de consulta](OBJETOS32.md#sql-server-com-ferramenta-externa-opcional) sem conectar ao servidor, use o comando abaixo.

```bash
astra run consulta.astra | python tools/astra_odbc.py --check
```

A execução real exige `pyodbc`, driver ODBC, `ASTRA_ODBC` e autorização de leitura no adaptador. A validação deste ciclo cobre a tradução local. Nenhum servidor SQL Server remoto foi usado.

## 3. O cliente HTTP consulta um serviço

O trecho a seguir pressupõe uma API local que responda em `/pedidos/7`. Salve-o como `consulta_web.astra` e execute `astra run consulta_web.astra --allow-net`. O exemplo SQLite anterior não inicia um servidor. A suíte testa HTTP local com o caso `http_loopback`. Este endereço de exemplo não foi consultado.

```astra
import http
import json

resposta = http.get("http://127.0.0.1:8080/pedidos/7")
if resposta["status"] == 200:
    dados = json.loads(resposta["body"])
    print(dados["centavos"])
else:
    print(resposta["status"])
```

Para uma resposta `{"centavos": 3870}`, o programa imprime `3870`. O método `http.post_json(url, json.dumps(dados))` envia JSON. Respostas 4xx e 5xx também retornam `status` e `body`. Verifique o status antes de decodificar. Falhas de transporte podem interromper a chamada.

A implementação aceita HTTPS e restringe HTTP simples a `127.0.0.1` e `[::1]`. O cliente aplica tempo global de 10 segundos e teto de 1 MiB ao corpo UTF-8. Redirecionamentos automáticos e proxy estão desligados. A permissão de rede pode alcançar serviços internos. O cliente não substitui um servidor web.

[Referência das bibliotecas](NATIVAS.md) · [Implementação HTTP](../crates/vm/src/automation/services.rs) · [Implementação SQLite](../crates/vm/src/automation/storage.rs)
