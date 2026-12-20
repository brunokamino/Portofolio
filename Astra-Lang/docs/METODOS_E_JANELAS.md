# Da regra de negócio à janela

Um pedido de R$ 250,00 precisa de uma decisão. O operador pode aprová-lo, mandá-lo para revisão ou fechar a janela e deixar tudo como está. A classe guarda o estado do pedido. A janela só decide qual método chamar.

Use uma compilação que inclua o [PR #20](https://github.com/brunokamino/Portofolio/pull/20). Os ZIPs publicados no PR #17 oferecem apenas a chamada de três argumentos. Na pasta `Astra-Lang`, compile com `cargo build --locked --release`. Nos comandos abaixo, substitua `./target/release/astra` por `.\target\release\astra.exe` no Windows.

## Um pedido, duas ações

Salve o [exemplo completo](../examples/dialogos/decisao.astra) ou use a cópia do repositório.

```python
import tkinter as tk

class Pedido:
    def __init__(self):
        self.estado = "pendente"

    def aprovar(self):
        self.estado = "aprovado"
        return self.estado

    def revisar(self):
        self.estado = "em revisão"
        return self.estado

pedido = Pedido()
resposta = tk.button(
    "Pedido 125", "Aprovar", pedido.aprovar,
    "Revisar", pedido.revisar, "Total de R$ 250,00. Como deseja continuar?"
)
print(resposta ?? "sem ação")
print(pedido.estado)
```

Execute em uma sessão gráfica com `tclsh` disponível no caminho do sistema e Tk 8.6 ou superior.

```sh
./target/release/astra run examples/dialogos/decisao.astra --gui
```

| Ação | Primeira linha impressa | Estado final do pedido |
| --- | --- | --- |
| Aprovar ou pressionar Enter | `aprovado` | `aprovado` |
| Revisar | `em revisão` | `em revisão` |
| Pressionar Esc ou fechar | `sem ação` | `pendente` |

A diferença entre `pedido.aprovar` e `pedido.aprovar()` é o momento da execução. Sem os parênteses, a Astra guarda o método junto com a instância. Com parênteses, ela muda o pedido antes de abrir a janela e tenta usar o texto devolvido como função.

### Formas aceitas

| Argumentos de `tk.button` | Comportamento |
| --- | --- |
| `titulo, rotulo, acao` | Um botão, compatível com o [exemplo original](../examples/button.astra) |
| `titulo, rotulo, acao, outro_rotulo, outra_acao` | Dois botões na mesma janela |
| Os cinco anteriores e `mensagem` | Mostra o texto acima dos botões |

Passe os argumentos na ordem indicada. As ações podem ser funções, métodos de classe ou métodos vinculados a instâncias. A VM chama a ação escolhida sem argumentos explícitos e devolve seu resultado. Se ela própria retornar `None`, use o estado do objeto para distinguir a decisão do cancelamento.

A janela é modal. Cada chamada inicia um processo Tcl/Tk e espera o encerramento. Os dois botões compartilham esse processo. A VM confere a permissão `--gui` e os tipos das ações antes de abrir a janela. O título, a mensagem e os rótulos chegam ao Tk como dados. O segundo rótulo precisa conter texto visível. Falhas ao iniciar o Tk são erros de execução. A interface ainda não oferece janelas persistentes ou um laço de eventos controlado pelo programa Astra.

## O mesmo método em objetos diferentes

Considere um cálculo de tarifas em que uma categoria cobra o dobro do valor básico. A função que soma as tarifas pode tratar os dois objetos da mesma forma.

```python
class Tarifa:
    def __init__(self, valor):
        self.valor = valor

    def calcular(self):
        return self.valor

class TarifaDupla(Tarifa):
    def calcular(self):
        return self.valor * 2

def totalizar(tarifas):
    total = 0
    for tarifa in tarifas:
        total = total + tarifa.calcular()
    return total

print(totalizar([Tarifa(10), TarifaDupla(20), Tarifa(5)]))
```

Execute `./target/release/astra run examples/metodos.astra`. O resultado é **55**. A subclasse herda o construtor e troca a implementação de `calcular`. O segundo objeto contribui com 40, enquanto o primeiro e o terceiro contribuem com 10 e 5.

### O que a máquina virtual reaproveita

Para resolver `tarifa.calcular()`, a VM procura a função correspondente à classe da tarifa. A entrada de cache associada ao nome agora guarda até três pares de identificadores de classe e função. Ela nunca guarda o objeto. Duas tarifas da mesma classe continuam lendo seus próprios valores.

| Chamada | Resolução | Resultado |
| --- | --- | ---: |
| `Tarifa(10)` | Localiza o método da classe básica | 10 |
| `TarifaDupla(20)` | Localiza a implementação da subclasse | 40 |
| `Tarifa(5)` | Reutiliza a primeira função com a nova instância | 5 |

Se uma instância receber um atributo com o nome do método, o atributo continua tendo prioridade sobre o método armazenado. As duas primeiras classes permanecem na entrada durante a execução. A terceira posição recebe a classe mais recente entre as demais. Esse arranjo evita perder todas as correspondências quando quatro classes se alternam, mas pode favorecer classes pouco usadas se elas surgirem primeiro. A capacidade é limitada aos primeiros 1.024 índices de constantes. O restante segue a resolução comum. Programas sem classes deixam de reservar esse vetor.

### Verificar o comportamento

```sh
cargo test --locked -p astra-vm alternating_classes_need_only_two_resolutions
cargo test --locked -p astra --test dialogos
xvfb-run -a python3 tools/test_dialogos.py
```

O último comando usa Linux com Tk, Xvfb e xauth instalados e o executável compilado em modo de distribuição. A suíte abre janelas em uma tela virtual, aciona os botões e confere o resultado e o estado do objeto. Para comparar duas compilações no mesmo computador, use `python3 tools/measure_methods.py CAMINHO_BASE CAMINHO_NOVO`. O teste alterna a ordem dos executáveis e verifica a soma a cada execução.
