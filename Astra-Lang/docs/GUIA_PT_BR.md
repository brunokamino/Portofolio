# Astra 0.12 · Guia da linguagem e biblioteca padrão

[Novos módulos nativos, arquivos grandes, SQL e HTTP](NATIVAS.md)

[Astra 0.12 · F17–F19 — compilador, tipos e orientação a objetos](F17_F19.md)

[Astra 0.10 · F15 — fábricas herdadas, memória, testes e desempenho](F15.md)

[Complemento da versão 0.9 — coleções, objetos e consultas](ASTRA_09.md)

[Interfaces gráficas e projetos](PROJETOS_UI.md) · [Índice da API nativa](INDICE_API.md)

A biblioteca nativa inclui 25 módulos, entre eles [AstraNum](ASTRANUM.md). Versão 0.12.0. Cada programa pode ser executado separadamente. Nas tabelas, as chamadas curtas omitem o prefixo do módulo.

## Índice

- [Seu primeiro programa](#inicio)
- [Declarações e expressões](#variaveis)
- [Funções sem importação](#colecoes)
- [Texto, listas e dicionários](#metodos)
- [Funções e controle de fluxo](#fluxo)
- [Classes e erros explícitos](#objetos)
- [math · Cálculos e precisão](#matematica)
- [math · Operações inteiras](#inteiros)
- [math · Ângulos e constantes](#angulos)
- [statistics · Distribuições](#estatistica)
- [random · Sorteios repetíveis](#sorteio)
- [time e datetime · Relógios](#tempo)
- [json · Dados estruturados](#json)
- [csv e re · Importação e busca](#csv)
- [pathlib, os e io · Arquivos](#arquivos)
- [argparse e logging · Terminal](#argumentos)
- [tkinter · Janelas de decisão](#janela)
- [Relatório por carteira](#relatorio)
- [Como localizar um erro](#diagnostico)
- [Astra e Python · Semântica](#comparacao)

<a id="inicio"></a>

## Seu primeiro programa

Salve o código em inicio.astra, em UTF-8. Abra o terminal na pasta da Astra, com o arquivo ao lado do executável. No Windows use .\astra.exe e no Linux ou macOS use ./astra.

| Assinatura ou recurso | O que faz | Exemplo curto |
|---|---|---|
| `astra --version` | Mostra a versão instalada. O manual usa a build 0.12.0 em desenvolvimento. | `astra --version` |
| `astra check arquivo.astra` | Verifica o programa sem executá-lo. | `astra check inicio.astra` |
| `astra run arquivo.astra` | Compila e executa o código-fonte. | `astra run inicio.astra` |
| `astra build arquivo.astra` | Gera bytecode ASTC v2. Use run para abrir o arquivo .astc. | `astra build inicio.astra` |
| `astra repl` | Abre o console interativo. Encerre blocos com uma linha vazia e saia com :quit. | `astra repl` |

```astra
import math as m
from statistics import mean

valores = [100, 200, 300]
print("Média", mean(valores))
print("Raiz", m.sqrt(144))
```

`astra run inicio.astra`

Saída no terminal

```text
Média 200.0
Raiz 12.0
```

Nos comandos do manual, substitua astra pelo caminho do executável se ele estiver fora do PATH. As funções dos módulos nativos recebem argumentos por posição. Nas assinaturas, colchetes indicam partes opcionais.

[Voltar ao índice](#índice)

<a id="variaveis"></a>

## Declarações e expressões

O bloco vars agrupa atribuições no escopo atual. Cada linha pode usar valores já declarados. Um nome sem valor recebe None. As anotações são informativas.

| Assinatura ou recurso | O que faz | Exemplo curto |
|---|---|---|
| `vars:` | Agrupa nomes sem repetir o mesmo nome no bloco. | `bonus: int` |
| `a ?? b` | Só avalia b se a for None. Zero, False e texto vazio permanecem válidos. | `0 ?? 50` |
| `x \|> f(a)` | Executa f(x, a). O resultado alimenta a próxima etapa. | `10 \|> somar(2)` |
| `f"..."` | Insere uma expressão no texto. Use chaves duplas para escrever chaves literais. | `f"{total}"` |
| `x += n` | Atualiza uma variável, campo ou item. Também há -= e *=. | `total += 1` |

```astra
def somar(valor, extra):
    return valor + extra

vars:
    bonus: int
    carteira = "ADM"
    riscos = {
        "ADM": 1500,
        "BPG": 900,
    }
    total =
        riscos.get(carteira) ?? 0 |>
        somar(bonus ?? 250)

print(f"{carteira} = {total}")
```

`astra run variaveis.astra`

Saída no terminal

```text
ADM = 1750
```

Use espaços para recuar o bloco. Fora de parênteses, colchetes ou chaves, deixe o operador no fim da linha e recue a próxima. Em a ?? b |> f, primeiro se escolhe o valor e depois se chama f.

[Voltar ao índice](#índice)

<a id="colecoes"></a>

## Funções sem importação

Use as funções globais diretamente. Para listas e dicionários, a atribuição compartilha a coleção. Uma fatia de lista cria uma cópia superficial.

| Assinatura ou recurso | O que faz | Exemplo curto |
|---|---|---|
| `len(x)` | Retorna a quantidade de elementos. Em texto, conta valores escalares Unicode. | `len("ação")` |
| `range(fim)` | Gera um intervalo de inteiros a partir de zero, sem incluir o fim. | `range(4)` |
| `range(início, fim[, passo])` | O passo pode ser negativo e deve ser diferente de zero. | `range(5, 0, -2)` |
| `append(lista, valor)` | Acrescenta um item à própria lista e retorna None. | `append(dados, 4)` |
| `keys(dicionário)` | Retorna uma lista de chaves na ordem de inserção. | `keys(risco)` |
| `tuple([itens])` | Cria uma sequência imutável a partir dos itens. | `tuple([1, 2])` |
| `bytes([itens])` | Cria uma sequência de inteiros de 0 a 255. | `bytes([65, 66])` |
| `set([itens])` | Remove repetições, mantendo a ordem da primeira ocorrência. | `set([1, 1, 2])` |
| `print(...)` | Comando de saída. Separa valores com espaços e encerra a linha. | `print("Total", 3)` |

```astra
dados = [n * 2 for n in range(5) if n > 1]
append(dados, 10)
print(dados, len(dados))
print(dados[::-1])
print([x for x in set([2, 2, 1])])
```

`astra run colecoes.astra`

Saída no terminal

```text
[4, 6, 8, 10] 4
[10, 8, 6, 4]
[2, 1]
```

Tuple, bytes e set aceitam até 100.000 itens na conversão. Um intervalo pode ser percorrido sem criar uma lista. Para diminuir a memória usada, filtre antes de armazenar os resultados.

[Voltar ao índice](#índice)

<a id="metodos"></a>

## Texto, listas e dicionários

Os métodos abaixo pertencem ao valor à esquerda do ponto. Use d.get quando uma chave puder faltar. Acesso direto por d[chave] exige que ela exista.

| Assinatura ou recurso | O que faz | Exemplo curto |
|---|---|---|
| `s.strip()` | Remove espaços e outros caracteres em branco das extremidades. | `" ADM ".strip()` |
| `s.upper() / s.lower()` | Converte o texto para maiúsculas ou minúsculas. | `"Adm".lower()` |
| `s.split([sep])` | Retorna uma lista. Sem separador, agrupa espaços em branco. | `"A,B".split(",")` |
| `s.startswith(p)` | Testa o prefixo e retorna um booleano. | `"ADM".startswith("A")` |
| `s.endswith(p)` | Testa o sufixo e retorna um booleano. | `"a.csv".endswith(".csv")` |
| `s.replace(a, b)` | Substitui todas as ocorrências de a por b. | `"1,5".replace(",", ".")` |
| `sep.join(textos)` | Une uma lista ou tupla de textos usando o separador. | `"-".join(["A", "B"])` |
| `a.append(x)` | Adiciona x ao fim da lista e retorna None. | `a.append(4)` |
| `a.pop()` | Retira e devolve o último item. Falha em lista vazia. | `a.pop()` |
| `a.reverse()` | Inverte a própria lista e retorna None. | `a.reverse()` |
| `d.get(k[, padrão])` | Retorna o valor da chave ou o padrão, que começa como None. | `d.get("ADM", 0)` |
| `d.keys() / d.values()` | Geram listas independentes de chaves ou valores em ordem de inserção. | `d.values()` |

```astra
d = {"ADM": 150, "BPG": 90}
nomes = d.keys()
d["CONT"] = 70
print(", ".join(nomes))
print(d.get(" adm ".strip().upper(), 0))
```

`astra run metodos.astra`

Saída no terminal

```text
ADM, BPG
150
```

As listas de chaves e valores são retratos do momento da chamada. A nova chave CONT aparece apenas se você consultar d.keys() novamente.

[Voltar ao índice](#índice)

<a id="fluxo"></a>

## Funções e controle de fluxo

Use def para nomear um cálculo reutilizável e yield para produzir um item por vez. Neste exemplo, apenas registros com valor positivo chegam ao relatório.

| Assinatura ou recurso | O que faz | Exemplo curto |
|---|---|---|
| `if / else` | Escolha um bloco de acordo com uma condição. | `if valor > 0:` |
| `for / while` | Percorra itens ou repita enquanto a condição for verdadeira. | `for x in dados:` |
| `break / continue` | Encerre o laço ou pule para a próxima iteração. | `continue` |
| `lambda` | Crie uma função com uma expressão. Nomes locais são capturados na criação. | `lambda n: n * 2` |
| `match / case` | Compare com literais em ordem. O caso _ cobre os restantes. | `case "ADM":` |
| `yield` | Suspenda a função até a próxima iteração. | `yield valor` |

```astra
def positivos(dados):
    for valor in dados:
        if valor > 0:
            yield valor

def classificar(n):
    match n:
        case 1:
            return "único"
        case _:
            return "grupo"

dobro = lambda n: n * 2
saida = [dobro(x) for x in positivos([3, -1, 0, 7])]
print(classificar(len(saida)), saida)
```

`astra run fluxo.astra`

Saída no terminal

```text
grupo [6, 14]
```

A compreensão de lista aceita um laço e um filtro opcional. Depois de um break, o gerador pode continuar do ponto em que parou. Para percorrê-lo desde o início, chame a função de novo.

[Voltar ao índice](#índice)

<a id="objetos"></a>

## Classes e erros explícitos

Uma classe pode herdar métodos de outra classe declarada antes no mesmo módulo. O exemplo verifica o valor antes de alterar o saldo.

| Assinatura ou recurso | O que faz | Exemplo curto |
|---|---|---|
| `class Filha(Base)` | Herda os métodos da classe indicada. A herança é simples. | `class Conta(Base):` |
| `__init__(self, ...)` | Inicializa os campos da instância. Deve retornar None. | `self.saldo = 0` |
| `raise Tipo(msg)` | Interrompe o fluxo com uma exceção explícita. | `raise ValueError("valor")` |
| `except Tipo as erro` | Captura a primeira exceção explícita compatível. | `except ValueError as erro:` |

```astra
class Base:
    def __init__(self, saldo):
        self.saldo = saldo

class Conta(Base):
    def pagar(self, valor):
        if valor <= 0:
            raise ValueError("Valor inválido")
        self.saldo -= valor

conta = Conta(500)
try:
    conta.pagar(100)
    conta.pagar(0)
except ValueError as erro:
    print(erro)
print(conta.saldo)
```

`astra run objetos.astra`

Saída no terminal

```text
Valor inválido
400
```

Também há TypeError, IndexError, KeyError, RuntimeError e ZeroDivisionError. Exception captura qualquer valor lançado com raise. Diagnósticos da VM e falhas nativas encerram a execução, mesmo dentro de try. Valide os dados antes de chamar uma função nativa.

[Voltar ao índice](#índice)

<a id="matematica"></a>

## math · Cálculos e precisão

Use import math. As chamadas curtas omitem o prefixo do módulo. A maior parte das operações devolve um número de ponto flutuante. Inteiros têm 64 bits com sinal e a VM rejeita resultados não finitos.

| Assinatura ou recurso | O que faz | Exemplo curto |
|---|---|---|
| `math.sqrt(x)` | Raiz quadrada de x, com x maior ou igual a zero. | `sqrt(144) → 12.0` |
| `math.exp(x)` | Calcula e elevado a x. | `exp(1) → 2.718281…` |
| `math.log(x[, base])` | Logaritmo natural ou na base indicada. Exige x positivo e base positiva diferente de 1. | `log(8, 2) → 3.0` |
| `math.log2(x)` | Logaritmo na base 2 de um número positivo. | `log2(32) → 5.0` |
| `math.log10(x)` | Logaritmo decimal de um número positivo. | `log10(1000) → 3.0` |
| `math.pow(x, y)` | Calcula x elevado a y, com resultado real finito. | `pow(2, 10) → 1024.0` |
| `math.fabs(x)` | Valor absoluto em ponto flutuante. | `fabs(-3.5) → 3.5` |
| `math.hypot(x, y)` | Comprimento da hipotenusa de um triângulo retângulo. | `hypot(3, 4) → 5.0` |
| `math.isfinite(x)` | Testa se x é finito. Todo número válido na VM já é finito. | `isfinite(42) → True` |
| `math.isclose(a, b[, rel[, abs]])` | Compara com tolerâncias não negativas. Os padrões são 0,000000001 e zero. | `isclose(1, 1.01, 0.02) → True` |
| `math.fsum(dados)` | Soma compensada de lista ou intervalo. Reduz perdas de precisão. | `fsum([0.1, 0.2]) → 0.300000…` |

```astra
import math

total = math.fsum([0.1, 0.2])
print(math.isclose(total, 0.3))
print(math.sqrt(144), math.hypot(3, 4))
```

`astra run matematica.astra`

Saída no terminal

```text
True
12.0 5.0
```

fsum aceita até 100.000 itens. Para somar valores monetários exatos, represente centavos com inteiros e use um acumulador inteiro. A soma compensada ainda produz um valor de ponto flutuante.

[Voltar ao índice](#índice)

<a id="inteiros"></a>

## math · Operações inteiras

Compare os resultados com números negativos. floor arredonda para baixo, ceil arredonda para cima e trunc descarta a parte fracionária.

| Assinatura ou recurso | O que faz | Exemplo curto |
|---|---|---|
| `math.ceil(x)` | Menor inteiro maior ou igual a x. | `ceil(-2.7) → -2` |
| `math.floor(x)` | Maior inteiro menor ou igual a x. | `floor(-2.7) → -3` |
| `math.trunc(x)` | Parte inteira em direção a zero. | `trunc(-2.7) → -2` |
| `math.factorial(n)` | Produto dos inteiros de 1 a n. Aceita inteiros de 0 a 20. O fatorial de zero vale 1. | `factorial(5) → 120` |
| `math.gcd(a, b)` | Máximo divisor comum de dois inteiros. | `gcd(12, 18) → 6` |
| `math.lcm(a, b)` | Mínimo múltiplo comum de dois inteiros. Se um for zero, retorna zero. | `lcm(4, 6) → 12` |
| `math.isqrt(n)` | Parte inteira da raiz quadrada de um inteiro não negativo. | `isqrt(27) → 5` |

```astra
import math

registros = 1050
por_lote = 200
lotes = math.ceil(registros / por_lote)
print("Lotes", lotes)
print(math.ceil(-2.7), math.floor(-2.7), math.trunc(-2.7))
```

`astra run inteiros.astra`

Saída no terminal

```text
Lotes 6
-2 -3 -2
```

Os cinco primeiros lotes comportam mil registros. O sexto recebe os cinquenta restantes. Verifique se por_lote é positivo antes de dividir.

[Voltar ao índice](#índice)

<a id="angulos"></a>

## math · Ângulos e constantes

As funções trigonométricas usam radianos. Converta graus antes de calcular o seno e converta o resultado das funções inversas quando precisar exibi-lo em graus.

| Assinatura ou recurso | O que faz | Exemplo curto |
|---|---|---|
| `math.pi` | Razão entre o comprimento de uma circunferência e seu diâmetro. | `pi → 3.141592…` |
| `math.e` | Base dos logaritmos naturais. | `e → 2.718281…` |
| `math.tau` | Uma volta completa em radianos, equivalente a 2 vezes pi. | `tau → 6.283185…` |
| `math.sin(x)` | Seno do ângulo x. | `sin(0) → 0.0` |
| `math.cos(x)` | Cosseno do ângulo x. | `cos(0) → 1.0` |
| `math.tan(x)` | Tangente do ângulo x. | `tan(0) → 0.0` |
| `math.asin(x)` | Arco seno de um valor entre −1 e 1. | `asin(1) → 1.570796…` |
| `math.acos(x)` | Arco cosseno de um valor entre −1 e 1. | `acos(1) → 0.0` |
| `math.atan(x)` | Arco tangente de x. | `atan(1) → 0.785398…` |
| `math.atan2(y, x)` | Ângulo do vetor (x, y). Informe y primeiro para preservar o quadrante. | `atan2(1, 0) → 1.570796…` |
| `math.sinh(x)` | Seno hiperbólico. | `sinh(0) → 0.0` |
| `math.cosh(x)` | Cosseno hiperbólico. | `cosh(0) → 1.0` |
| `math.tanh(x)` | Tangente hiperbólica. | `tanh(0) → 0.0` |
| `math.degrees(x)` | Converte radianos em graus. | `degrees(math.pi) → 180.0` |
| `math.radians(x)` | Converte graus em radianos. | `radians(180) → 3.141592…` |

```astra
import math
print(math.degrees(math.atan2(1, 0)))
print(math.isclose(math.sin(math.radians(30)), 0.5))
```

`astra run angulos.astra`

Saída no terminal

```text
90.0
True
```

As três constantes são valores. Escreva math.pi sem parênteses. As outras chamadas da tabela usam o prefixo math.

[Voltar ao índice](#índice)

<a id="estatistica"></a>

## statistics · Distribuições

Escolha as funções populacionais quando tiver todos os registros do conjunto que deseja descrever. Use as amostrais quando estimar a variância de uma população a partir de uma amostra.

| Assinatura ou recurso | O que faz | Exemplo curto |
|---|---|---|
| `statistics.mean(dados)` | Média aritmética dos valores. | `mean([2, 4, 6]) → 4.0` |
| `statistics.fmean(dados)` | Média em ponto flutuante. Nesta versão, usa o mesmo cálculo de mean. | `fmean(range(1, 4)) → 2.0` |
| `statistics.median(dados)` | Mediana. Com quantidade par, calcula a média dos dois valores centrais. | `median([1, 8, 3, 5]) → 4.0` |
| `statistics.variance(dados)` | Variância amostral, com divisor n − 1. | `variance([2, 4, 6]) → 3.999999…` |
| `statistics.pvariance(dados)` | Variância populacional, com divisor n. | `pvariance([2, 4, 6]) → 2.666666…` |
| `statistics.stdev(dados)` | Desvio padrão amostral. | `stdev([2, 4, 6]) → 1.999999…` |
| `statistics.pstdev(dados)` | Desvio padrão populacional. | `pstdev([2, 4, 6]) → 1.632993…` |

```astra
import statistics as s

pagamentos = [100, 110, 120, 130, 1040]
print("Média", s.mean(pagamentos))
print("Mediana", s.median(pagamentos))
print("Dispersão", s.pstdev(pagamentos))
```

`astra run estatistica.astra`

Saída no terminal

```text
Média 300.0
Mediana 120.0
Dispersão 370.1351104664349
```

O valor 1040 eleva a média. A mediana continua em 120. As funções aceitam lista ou range com 1 a 100.000 números. variance e stdev exigem pelo menos dois. Todos os resultados são de ponto flutuante.

[Voltar ao índice](#índice)

<a id="sorteio"></a>

## random · Sorteios repetíveis

Cada VM mantém uma sequência pseudoaleatória. A semente inicial é zero. Uma semente explícita permite repetir uma simulação na mesma versão da Astra.

| Assinatura ou recurso | O que faz | Exemplo curto |
|---|---|---|
| `random.seed(n)` | Reinicia a sequência com uma semente inteira e retorna None. | `seed(42)` |
| `random.random()` | Número de ponto flutuante de zero inclusive a um exclusivo. | `random()` |
| `random.randint(a, b)` | Inteiro de a até b, incluindo as duas pontas. Exige a menor ou igual a b. | `randint(1, 6)` |
| `random.randrange(fim)` | Sorteia um inteiro de range(fim). Também aceita início, fim e passo opcional. | `randrange(2, 11, 2)` |
| `random.uniform(a, b)` | Sorteia um número de ponto flutuante entre os limites. | `uniform(0, 10)` |
| `random.choice(dados)` | Escolhe um item de lista ou intervalo não vazio. | `choice(["A", "B"])` |
| `random.shuffle(lista)` | Embaralha a lista original e retorna None. | `shuffle(["A", "B"])` |

```astra
import random

random.seed(42)
equipes = ["ADM", "BPG", "CONT"]
random.shuffle(equipes)
print(equipes)
print(random.choice(equipes))
print(random.randint(1, 6))
```

`astra run sorteio.astra`

Saída no terminal

```text
["ADM", "CONT", "BPG"]
ADM
1
```

choice e shuffle aceitam até 100.000 itens. Em randrange, o limite final fica de fora e o passo não pode ser zero. O gerador é determinístico e inadequado para senhas ou tokens de acesso.

[Voltar ao índice](#índice)

<a id="tempo"></a>

## time e datetime · Relógios

Para medir uma tarefa, subtraia duas leituras do mesmo relógio monotônico. Para identificar quando um evento ocorreu, use uma data em UTC.

| Assinatura ou recurso | O que faz | Exemplo curto |
|---|---|---|
| `time.time()` | Segundos desde 1º de janeiro de 1970 UTC, com parte fracionária. | `time()` |
| `time.monotonic()` | Segundos desde uma origem interna da VM. Use a diferença entre leituras. | `monotonic()` |
| `time.perf_counter()` | Cronômetro em segundos. Compartilha a origem de monotonic nesta versão. | `perf_counter()` |
| `datetime.now()` | Retorna o instante atual em texto RFC 3339, em UTC. | `now()` |
| `datetime.fromtimestamp(t)` | Converte segundos Unix inteiros para texto RFC 3339 em UTC. | `fromtimestamp(0)` |

```astra
import time
import datetime

inicio = time.perf_counter()
valores = [x * x for x in range(100)]
duracao = time.perf_counter() - inicio

print(datetime.fromtimestamp(0))
print(len(valores), duracao >= 0)
```

`astra run tempo.astra`

Saída no terminal

```text
1970-01-01T00:00:00Z
100 True
```

O Z no final da data indica UTC. A biblioteca não aplica o fuso de Brasília. fromtimestamp recebe segundos inteiros. time.time() devolve um número fracionário e exige conversão, por exemplo com math.floor.

[Voltar ao índice](#índice)

<a id="json"></a>

## json · Dados estruturados

JSON mantém a distinção entre texto, número, booleano, ausência de valor e coleções. Em Astra, null vira None e os objetos viram dicionários.

| Assinatura ou recurso | O que faz | Exemplo curto |
|---|---|---|
| `json.loads(texto)` | Converte um documento JSON em um valor Astra. Se a chave se repetir, o último valor prevalece. | `loads('{"n":2}')` |
| `json.dumps(valor)` | Gera texto JSON compacto. As chaves de objetos devem ser textos. | `dumps([True, None])` |

```astra
import json

texto = '{"carteira":"ADM","valor":150,"bonus":null}'
registro = json.loads(texto)
registro["valor"] += registro.get("bonus") ?? 20
registro["ativo"] = True

saida = json.dumps(registro)
print(saida)
print(json.loads(saida)["valor"])
```

`astra run json.astra`

Saída no terminal

```text
{"carteira":"ADM","valor":170,"bonus":null,"ativo":true}
170
```

Cada documento aceita até 1 MiB, 64 níveis de aninhamento e 100.000 nós. Ciclos, tipos incompatíveis e números não representáveis interrompem a execução. json.loads lê texto. Use io.read_text para obter o conteúdo de um arquivo.

[Voltar ao índice](#índice)

<a id="csv"></a>

## csv e re · Importação e busca

O leitor CSV inclui o cabeçalho como primeira linha. Todos os campos chegam como texto. Isso preserva zeros à esquerda em códigos de contrato.

| Assinatura ou recurso | O que faz | Exemplo curto |
|---|---|---|
| `csv.loads(texto)` | Lê CSV separado por vírgulas e retorna uma lista de listas. Exige a mesma quantidade de campos por registro. | `loads("id,v\n01,8")` |
| `csv.dumps(linhas)` | Converte listas de campos de texto em CSV. Escapa aspas e vírgulas e inclui a quebra final. | `dumps([["01","8"]])` |
| `re.search(padrão, texto)` | Retorna True se alguma parte do texto corresponder ao padrão. | `search("[0-9]", "A2")` |
| `re.findall(padrão, texto)` | Lista as correspondências completas, sem sobreposição, em ordem de ocorrência. | `findall("[0-9]+", "A2 B15")` |

```astra
import csv
import re

linhas = csv.loads("contrato,grupo\n001,ADM\nA12,BPG")
validas = [linhas[0]]
for linha in linhas[1:]:
    if re.search("^[0-9]+$", linha[0]):
        validas.append(linha)

print(csv.dumps(validas).strip())
print(re.findall("[0-9]+", "ADM 150 e BPG 80"))
```

`astra run csv.astra`

Saída no terminal

```text
contrato,grupo
001,ADM
["150", "80"]
```

O leitor em memória aceita até 1.000.000 de campos e 32 MiB por padrão. Para arquivos maiores, use [csv.read_batch](NATIVAS.md). Em regex, use textos de até 1 MiB e padrões de até 4.096 bytes. findall aceita até 10.000 ocorrências. O motor regex do Rust não aceita referências retroativas nem verificações de contexto como lookahead.

[Voltar ao índice](#índice)

<a id="arquivos"></a>

## pathlib, os e io · Arquivos

Execute em uma pasta de testes. O exemplo confere se o nome já existe antes de gravar. A opção --allow-io dá ao programa acesso ao sistema de arquivos com as permissões da sua conta.

| Assinatura ou recurso | O que faz | Exemplo curto |
|---|---|---|
| `os.platform()` | Identifica o sistema operacional com um texto como linux, windows ou macos. | `platform()` |
| `os.getcwd()` | Retorna o diretório de trabalho atual. Exige --allow-io. | `getcwd()` |
| `pathlib.join(a, b)` | Combina duas partes de caminho conforme as regras do sistema. Não cria pastas. | `join("dados", "a.csv")` |
| `pathlib.name(caminho)` | Obtém o componente final do caminho, ou texto vazio se não houver nome. | `name("dados/a.csv")` |
| `pathlib.exists(caminho)` | Testa a existência do caminho. Exige --allow-io. | `exists(".")` |
| `io.write_text(caminho, texto)` | Cria ou sobrescreve o arquivo em UTF-8. Retorna o número de bytes gravados. Exige --allow-io. | `write_text("teste.txt", "Olá")` |
| `io.read_text(caminho)` | Lê um arquivo UTF-8 de até 32 MiB por padrão. Exige --allow-io. | `read_text("teste.txt")` |

```astra
import os
import pathlib
import io

arquivo = pathlib.join(os.getcwd(), "astra_demo.txt")
if pathlib.exists(arquivo):
    print("Arquivo preservado")
else:
    n = io.write_text(arquivo, "Olá")
    print(pathlib.name(arquivo), n)
    print(io.read_text(arquivo))
```

`astra run arquivos.astra --allow-io`

Saída no terminal

```text
astra_demo.txt 4
Olá
```

Saída da primeira execução em uma pasta vazia. Olá tem três caracteres e ocupa quatro bytes em UTF-8. O caminho relativo parte do diretório de trabalho. A pasta de destino deve existir.

[Voltar ao índice](#índice)

<a id="argumentos"></a>

## argparse e logging · Terminal

Use -- para separar as opções da VM dos argumentos do seu programa. A consulta de argumentos é textual e diferencia letras maiúsculas de minúsculas.

| Assinatura ou recurso | O que faz | Exemplo curto |
|---|---|---|
| `argparse.get(chave)` | Retorna o texto logo após a primeira ocorrência com sucessor, ou None quando não há par. | `get("--carteira")` |
| `argparse.flag(chave)` | Testa a presença exata da chave nos argumentos. | `flag("--detalhes")` |
| `logging.info(msg)` | Escreve uma mensagem informativa na saída de erro e retorna None. | `info("Início")` |
| `logging.warning(msg)` | Escreve um aviso na saída de erro e retorna None. | `warning("Sem dados")` |

```astra
import argparse
import logging

grupo = argparse.get("--carteira") ?? "ADM"
if argparse.flag("--detalhes"):
    logging.info("Filtro aplicado")
if grupo == "":
    logging.warning("Carteira vazia")
print(grupo)
```

`astra run argumentos.astra -- --carteira BPG --detalhes`

Saída no terminal

```text
BPG
```

A saída normal contém o nome da carteira. O registro [Logging.info] Filtro aplicado vai para stderr. Use --carteira BPG em dois argumentos. A forma --carteira=BPG é um único texto e não corresponde à chave.

[Voltar ao índice](#índice)

<a id="janela"></a>

## tkinter · Janelas de decisão

Este adaptador abre uma janela modal com um ou dois botões. O programa aguarda o fechamento da janela. É preciso ter tclsh no PATH, Tk 8.6 ou superior e uma sessão gráfica ativa.

| Assinatura ou recurso | O que faz | Exemplo curto |
|---|---|---|
| `tkinter.button(título, rótulo, função)` | Abre a janela. Um clique ou Enter chama a função sem argumentos e devolve seu resultado. Fechar ou usar Esc retorna None. | `button("Astra", "OK", aceitar)` |

```astra
import tkinter as tk

def aceitar():
    return "Confirmado"

resposta = tk.button("Astra", "Confirmar", aceitar)
print(resposta ?? "Cancelado")
```

`astra run janela.astra --gui`

Resultado previsto na janela

```text
Clique ou Enter → Confirmado
Esc ou fechar → Cancelado
```

Passe `aceitar` sem parênteses para adiar a execução até o clique. Para oferecer duas opções, use `tk.button(titulo, rotulo, acao, outro_rotulo, outra_acao)`. Um sexto argumento opcional mostra uma mensagem. Veja [como vincular os botões aos métodos de um pedido](METODOS_E_JANELAS.md). As duas ações exigem a compilação que inclui o PR #20. A janela é modal e não expõe `Tk()` ou `mainloop()`.

[Voltar ao índice](#índice)

<a id="relatorio"></a>

## Relatório por carteira

Este programa reproduz um agrupamento com soma por carteira. Cada chave recebe o acumulado em centavos. O identificador da carteira é normalizado para que “ adm ” e “ADM” pertençam ao mesmo grupo.

| Assinatura ou recurso | O que faz | Exemplo curto |
|---|---|---|
| `Entrada` | Lista de dicionários com carteira e valor em centavos. | `{"carteira":"ADM","valor":15000}` |
| `Acumulador` | O padrão zero inicializa o primeiro pagamento de cada grupo. | `totais.get(chave, 0)` |
| `Saída` | Um objeto JSON com um total inteiro por carteira. | `json.dumps(totais)` |

```astra
import json

def agrupar(linhas):
    totais = {}
    for item in linhas:
        chave = item["carteira"].strip().upper()
        valor = item.get("valor") ?? 0
        totais[chave] = totais.get(chave, 0) + valor
    return totais

pagamentos = [
    {"carteira": " adm ", "valor": 15000},
    {"carteira": "BPG", "valor": 8000},
    {"carteira": "ADM", "valor": 5000},
    {"carteira": "BPG", "valor": None},
]

print(pagamentos |> agrupar |> json.dumps)
```

`astra run relatorio.astra`

Saída no terminal

```text
{"ADM":20000,"BPG":8000}
```

Conferência em reais — ADM soma R$ 200,00 e BPG soma R$ 80,00. Neste exemplo a regra de negócio considera valor ausente ou nulo igual a zero. Se o dado for obrigatório, rejeite essa linha antes de somar.

[Voltar ao índice](#índice)

<a id="diagnostico"></a>

## Como localizar um erro

Comece com astra check para verificar a sintaxe. Depois, execute com dados pequenos. As mensagens da VM mostram linha e coluna. Em erros de sintaxe, confira também a linha anterior.

| Assinatura ou recurso | O que faz | Exemplo curto |
|---|---|---|
| `Chave ausente` | Use get para evitar a falha em acesso opcional. | `d.get("id") ?? 0` |
| `Divisão por zero` | Confira o denominador antes de calcular a média. | `if len(dados) > 0:` |
| `Tipo incorreto` | CSV fornece texto. Para números em formato JSON válido, analise o campo com json.loads. | `json.loads("150")` |
| `Erro de domínio` | Confira os limites antes da chamada. sqrt exige um valor não negativo. | `if n >= 0:` |
| `Acesso desativado` | Revise o programa antes de habilitar leitura e escrita. | `--allow-io` |
| `Função desconhecida` | Confira o módulo e o nome no índice. A Astra implementa apenas parte das APIs do Python. | `math.fsum(dados)` |
| `Etapas esgotadas` | Procure laços sem término. O limite também contabiliza trabalho nativo. | `--max-steps 100000` |

```astra
import statistics

def media_segura(dados):
    if len(dados) == 0:
        return None
    return statistics.mean(dados)

print(media_segura([]) ?? "Sem dados")
print(media_segura([10, 20, 30]))
```

`astra run diagnostico.astra`

Saída no terminal

```text
Sem dados
20.0
```

O conteúdo foi conferido na Astra 0.12.0. As funções globais, os métodos e os comandos da CLI são apresentados à parte das 132 funções dos módulos. Os exemplos usam dados fictícios.

[Voltar ao índice](#índice)

<a id="comparacao"></a>

## Astra e Python · Semântica

A sintaxe descreve como escrever o código. A semântica define o que ele faz. As duas linguagens compartilham a ordem de avaliação de muitas expressões, os laços por iteração e as referências a coleções mutáveis. Compare o mesmo programa abaixo.

| Assinatura ou recurso | O que faz | Exemplo curto |
|---|---|---|
| `Chaves True e 1` | Astra mantém duas entradas. Python considera as chaves iguais e conserva o último valor atribuído. | `d[True]` |
| `Consulta de chaves` | Astra devolve uma lista com as chaves atuais. Python devolve uma visão que acompanha mudanças no dicionário. | `d.keys()` |
| `Inteiros` | Astra usa inteiros com sinal de 64 bits e sinaliza estouro. Em Python o inteiro pode crescer além desse limite. | `2 * 9223372036854775807` |
| `Condições numéricas` | Astra separa booleanos de números. No Python, True + 1 resulta em 2. | `True + 1` |
| `Erros` | Na F27, except também captura divisão por zero e falhas de leitura de índices e chaves. Estouro de i64 continua fatal. | `except ZeroDivisionError:` |

```astra
d = {True: "ativo", 1: "um"}
print(len(d), d[True])

risco = {"ADM": 1500, "BPG": 900}
nomes = risco.keys()
risco["CONT"] = 700
print(len(nomes))
```

`astra run comparacao.astra`

Saída no terminal

```text
2 ativo
2
```

No Python 3, a primeira linha imprime 1 um e a segunda imprime 3. Observe também a sintaxe exclusiva em relação ao Python. O bloco vars, o operador ?? e o encadeamento |> exigem a Astra. Os exemplos de estouro e soma booleana na tabela ilustram operações rejeitadas pela Astra.

[Voltar ao índice](#índice)


## F27 · Fluxo de execução

```astra
def classificar(valor):
    if valor < 0:
        return "negativo"
    elif 0 <= valor < 1e3:
        return "normal"
    else:
        return "alto"

def media(total, quantidade):
    try:
        return total / quantidade
    except ZeroDivisionError:
        return 0
    finally:
        print("fim do cálculo")

valor = media(2 ** 8, 4)
print(classificar(valor), f"{valor:.2f}")
print(media(2, 0))
```

Saída esperada

```text
fim do cálculo
normal 64.00
fim do cálculo
0
```

## F28 · AstraNum

A [biblioteca numérica nativa](ASTRANUM.md) importa vetores e matrizes de listas. Em matmul, o terceiro argumento opcional limita a quantidade de threads. A última linha soma o mesmo vetor às duas linhas da matriz.

```astra
import astranum as an

a = an.array([[1, 2], [3, 4]])
b = an.array([[5, 6], [7, 8]])
produto = an.matmul(a, b, 2)

print(produto)
print(an.shape(produto), an.dtype(produto), an.nbytes(produto))
print(an.transpose(produto))
print(an.dot([1, 2, 3], [4, 5, 6]))
print(produto .+ an.array([10, 20]))
```

Saída esperada

```text
[[19, 22], [43, 50]]
[2, 2] int64 32
[[19, 43], [22, 50]]
32
[[29, 42], [53, 70]]
```
