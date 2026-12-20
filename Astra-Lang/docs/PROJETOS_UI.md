# Guia de projetos e janelas

Projetos e formulários estão disponíveis desde o PR #26. Para instalar pelo nome, compile a revisão com suporte ao catálogo. A prévia distribuída no PR #25 ainda não os reconhece.

## Primeiros passos

Com a edição Language desta revisão, coloque a pasta de `astra` no PATH ou use o caminho completo. Se estiver trabalhando com o código do PR, abra `Astra-Lang`, execute `cargo build --release --locked -p astra` e use o executável em `target/release`. O compilador Rust e o Cargo são necessários apenas para gerar esse executável a partir dos fontes.

Crie um projeto em uma pasta que ainda não existe.

```sh
astra new Agenda --gui
cd Agenda
astra check
astra test
astra run
```

O projeto inicial abre um cadastro e exibe um resumo. Os dados ficam na memória durante a execução. Para começar pelo terminal, use `astra new Agenda` sem a opção gráfica.

## A primeira janela

Para exibir janelas, instale Tcl/Tk 8.6 com `tclsh` no PATH e use uma sessão gráfica. O código Astra chama a VM em Rust, que inicia um único processo Tk na primeira janela e o reutiliza nas seguintes. Essa integração dispensa Python. O controle volta ao programa quando a janela se fecha.

Substitua o conteúdo de `main.astra` por este exemplo. Execute com `astra run` no projeto gráfico ou com `astra run main.astra --gui` fora dele.

```astra
import astraui as ui

nome = ui.ask("Agenda", "Como você se chama?")
if nome != None:
    ui.message("Agenda", "Olá, " + nome)
```

`None` indica cancelamento. Uma resposta vazia confirmada retorna `""`. Para pedir uma confirmação, use `ui.confirm("Agenda", "Continuar?")`, que devolve um booleano.

## Formulário de cadastro

```astra
import astraui as ui

dados = ui.form("Novo contato", [
    ui.label("Preencha os dados do contato."),
    ui.input("nome", "Nome"),
    ui.select("grupo", "Grupo", ["Pessoal", "Trabalho"]),
    ui.text("notas", "Observações"),
    ui.check("ativo", "Contato ativo", True)
], "Continuar")

if dados != None:
    ui.message("Resumo", dados["nome"] + " / " + dados["grupo"])
```

A primeira string de cada campo é a chave do resultado e a segunda é o rótulo visível. A chave fica estável quando o rótulo muda. Os campos são dispostos na ordem da lista. Em um formulário longo aparece uma barra de rolagem.

| Chamada | Uso e retorno |
| --- | --- |
| `ui.form(title, fields, ok="OK", cancel="Cancelar")` | Abre a janela. Retorna dicionário ou `None`. |
| `ui.label(caption)` | Texto de orientação, sem chave no resultado. |
| `ui.input(key, caption, initial="", placeholder=None)` | Texto de uma linha. Identificadores como "0012" mantêm os zeros. |
| `ui.password(key, caption, placeholder=None)` | Mascara a digitação. O resultado é texto simples em memória. Evite imprimir ou registrar o campo. |
| `ui.text(key, caption, initial="", placeholder=None)` | Texto com múltiplas linhas. |
| `ui.check(key, caption, checked=False)` | Retorna `True` ou `False`. |
| `ui.select(key, caption, options, initial=None)` | Lista de 1 a 500 textos. Começa na primeira opção ou na opção inicial informada. |
| `ui.table(key, caption, headers, rows, placeholder=None, page_size=None)` | Tabela com filtro. Retorna índice da linha original a partir de zero ou `None`. |
| `ui.choose(title, headers, rows, page_size=None, placeholder=None)` | Devolve a linha completa selecionada ou `None`. |
| `ui.ask(title, caption, initial="")` | Solicita uma resposta de uma linha. |
| `ui.message(title, caption)` | Apresenta um aviso e aguarda o fechamento. |
| `ui.confirm(title, caption)` | Devolve verdadeiro somente se a ação for confirmada. |

Esc cancela. Ctrl+Enter confirma. Enter confirma em campos de uma linha. O X da janela cancela. Cada formulário aceita até 64 itens contando os títulos das abas e os controles visíveis e cada chave precisa ser única. A especificação e a resposta em JSON têm limite individual de 1 MiB.

## Pesquisa de dados em tabela

```astra
import astraui as ui

linhas = [["ADM", 125, 38], ["Solar", 96, 31], ["CL", 115, 41]]
item = ui.choose("Produção por carteira", ["Carteira", "Discagens", "Atendidas"], linhas)
if item != None:
    ui.message(item[0], f"Atendidas: {item[2]}")
```

Digite parte do nome de uma carteira, selecione uma linha e confirme. O filtro ignora maiúsculas e minúsculas. Duplo clique em uma linha confirma o formulário. Cada linha deve ter o mesmo número de células que o cabeçalho. Use texto, números, booleanos ou `None`. O limite é de 16 colunas e 2.000 linhas por tabela, dentro do limite total do formulário. Para conjuntos maiores, consulte o banco em lotes com ordenação estável. O controle pagina os dados recebidos em memória.

## Módulos e dependências locais

O projeto usa `astra.json` com `{"format":1,"gui":true}` ou `false`. O arquivo de entrada é `main.astra`. Revise o manifesto antes de executar projetos de terceiros. A opção de interface gráfica do manifesto vale para a execução do projeto. Permissões de arquivos, rede e banco de dados continuam separadas.

Crie o arquivo `vendor/taxas.astra` dentro do projeto.

```astra
def total(n):
    return n + 1
```

Troque o conteúdo de `main.astra` pelo exemplo abaixo.

```astra
import taxas
print(taxas.total(41))
```

```sh
astra add vendor/taxas.astra
astra list
astra verify
astra run
```

O programa imprime `42`. O arquivo `astra.lock` registra caminho e SHA-256. Guarde o manifesto, o arquivo de versões fixadas, os módulos em `vendor` e os fontes do projeto no controle de versão. O cache local fica em `.astra-packages`.

| Comando | Efeito |
| --- | --- |
| `astra add vendor/taxas.astra` | Analisa o arquivo, cria a cópia em cache e recusa nomes já instalados. |
| `astra list` | Lista nomes, hashes e caminhos fixados. |
| `astra install` | Restaura o cache a partir dos arquivos locais conferindo o hash. Exige pelo menos uma dependência. |
| `astra verify` | Confere fontes, cache e conflitos com nomes locais. |
| `astra update taxas` | Após revisar as mudanças no fonte local, fixa seu novo conteúdo. |
| `astra remove taxas` | Retira a referência do arquivo de versões. Preserva o fonte e o cache. |

Os módulos adicionados por caminho são arquivos individuais dentro do projeto. O catálogo é uma opção adicional para instalar módulos pelo nome.

## Instalar bibliotecas pelo nome

O gerenciador de catálogo é uma prévia posterior ao PR #26. Para conferir se a sua VM tem o recurso, procure `NAME==X.Y.Z` em `astra --help`. Esta primeira adoção exige um executável que inclua o novo comando. Depois, os módulos compatíveis escritos em Astra podem ser atualizados sem reinstalar a linguagem.

Dentro da pasta de um projeto, instale duas bibliotecas de uso geral.

```sh
astra install itertools
astra install collections==1.0.0
astra list
astra verify
```

Salve em `main.astra` e execute `astra run`.

```astra
import itertools
import collections

print(itertools.batched([1, 2, 3, 4, 5], 2))
print(itertools.accumulate([100, -20, 5]))
print(collections.counter(["ADM", "CL", "ADM"])["ADM"])
```

```text
[[1, 2], [3, 4], [5]]
[100, 80, 85]
2
```

| Função | Resultado |
| --- | --- |
| `itertools.batched(valores, tamanho)` | Separa lotes consecutivos e conserva o último lote incompleto. |
| `itertools.pairwise(valores)` | Devolve pares consecutivos. |
| `itertools.accumulate(valores, initial=0)` | Soma os valores progressivamente a partir do saldo inicial. |
| `itertools.chain(grupos)` | Concatena as sequências de uma coleção. |
| `collections.counter(valores)` | Conta ocorrências por chave. |
| `collections.group_by(linhas, coluna)` | Agrupa dicionários por valor da coluna. |
| `collections.unique(valores)` | Mantém a primeira ocorrência de cada chave na ordem de entrada. |

Esses módulos opcionais, inspirados na biblioteca padrão de Python, materializam listas e dicionários em memória. Use sequências finitas e chaves que possam ser usadas em dicionários. Pacotes Python do PyPI não são aceitos.

### Como atualizar e voltar atrás

- `astra install itertools` escolhe a versão compatível mais recente na primeira instalação. Repetir o comando respeita a versão já fixada.
- `astra update itertools` procura uma versão mais recente compatível. A partir de 1.0.0, conserva a série principal: 1.10.0 vem depois de 1.2.0, mas não avança para 2.0.0. Em versões experimentais, 0.2.3 pode avançar dentro de 0.2, e 0.0.3 permanece fixada. Para atravessar esses limites, escolha a versão exata com `install NAME==X.Y.Z`.
- `astra install itertools==1.0.0` escolhe uma versão exata, inclusive para voltar atrás. Para avançar da série 1 para a 2 também é necessário escolher a versão exata.
- `astra install` restaura as dependências fixadas no projeto. Reutiliza pacotes válidos em cache sem rede e busca os ausentes pelo número e hash registrados.
- `astra remove itertools` retira a referência deste projeto. O cache é preservado.

Ao selecionar outra versão, a CLI consulta seu índice e reutiliza o arquivo em cache se ele tiver o conteúdo esperado. Voltar para uma versão já armazenada evita baixar novamente o fonte; ainda é necessário acessar o índice. Restaurar a versão já fixada com `astra install` dispensa o índice e a rede quando o cache está íntegro.

Guarde `astra.lock` junto aos fontes. A VM usa a cópia local na execução. Um aplicativo já distribuído conserva os módulos compilados nele. Gere outra pasta com `astra package` para entregar mudanças aos usuários desse aplicativo.

### Instalações interrompidas e verificações

Cada projeto aceita uma alteração de pacotes por vez. Enquanto um `install`, `add`, `update` ou `remove` estiver em andamento, outro comando de alteração encerra com `another package operation is active`. Aguarde o primeiro terminar e repita o segundo. A execução do programa continua usando a versão já fixada enquanto uma atualização é baixada.

A CLI grava o conteúdo em um arquivo temporário, valida e publica o arquivo completo antes de substituir `astra.lock`. Erros de download, tamanho, sintaxe, integridade ou versão preservam a seleção anterior. Os temporários e o marcador `astra.lock.busy` são removidos ao encerrar normalmente, inclusive em erros tratados. Se o processo for encerrado à força ou o computador desligar, confirme que nenhum comando de pacotes está ativo antes de remover o marcador e repetir a operação. Seu conteúdo informa o identificador do processo. Temporários `.astra-lock-*.tmp` na raiz e `.astra-cache-*.tmp` no cache podem ser removidos nessa mesma condição. Novos projetos já ignoram esses arquivos de trabalho no Git.

`astra verify` confere os metadados de versão e o conteúdo do cache. A execução também rejeita registros de catálogo inválidos ou cache alterado. A restauração identifica um arquivo `NAME.astra` ou uma pasta `NAME` local que esconda um pacote do catálogo; renomeie o módulo conflitante antes de continuar. Links simbólicos no diretório ou nos arquivos do cache são rejeitados. Se um arquivo de cache foi alterado, a CLI informa o erro; após conferir `astra.lock` e a origem, remova a cópia alterada e execute `astra install` para restaurá-la.

Execute os comandos na pasta do projeto e mantenha o arquivo de entrada junto de `astra.lock`. Nesta prévia, scripts em subdiretórios não procuram automaticamente o arquivo de dependências na pasta superior.

### Catálogo local ou HTTPS

Por padrão, a CLI procura o catálogo em `Astra-Lang/registry` na branch pública `main` do repositório brunokamino/Portofolio. Até o merge do catálogo, use uma cópia do código desta revisão. Abra o terminal em `Astra-Lang` e defina a origem antes de entrar na pasta do projeto.

```powershell
$env:ASTRA_REGISTRY = (Resolve-Path .\registry).Path
```

```sh
export ASTRA_REGISTRY="$PWD/registry"
```

Também é possível configurar uma URL HTTPS de confiança. HTTP simples é restrito a testes locais em 127.0.0.1. Cada pacote tem um diretório com `index.json` e um arquivo `X.Y.Z.astra` por versão. O índice aponta para a versão de API 1 e o SHA-256 do conteúdo UTF-8. Cada arquivo pode ter até 1 MiB. Não há scripts de instalação nem resolução de dependências transitivas. A verificação de integridade não autentica o autor. Confira a origem antes de instalar e de atualizar.

## Testes e distribuição

Crie `test_taxas.astra` na raiz do projeto com o módulo anterior instalado.

```astra
import taxas
if taxas.total(41) != 42:
    raise ValueError("Total inesperado")
```

`astra test` roda os arquivos `test_*.astra` da raiz em ordem, em processos separados sem permissões adicionais. Uma falha gera código de saída diferente de zero. O teste inicial criado com o projeto serve como demonstração. Adicione testes das suas regras de negócio.

```sh
astra check
astra verify
astra test
astra build
astra package dist
```

`build` produz `main.astc`. `package` compila novamente, inclui os módulos no bytecode e cria uma pasta nova com a VM da plataforma e um iniciador. Use `Start.cmd` no Windows e `./Start.command` no Linux ou macOS. No terminal também é possível iniciar com `./astra run main.astc --gui` ou `.\astra.exe run main.astc --gui` conforme o sistema.

Envie a pasta inteira. Para outro sistema ou arquitetura, gere o pacote com a VM do destino. A pasta deve ser inédita para evitar sobrescrita. Arquivos de dados externos, Tcl/Tk e permissões extras ficam a cargo de quem distribui. Os avisos de dependências acompanham o pacote quando estão na pasta `licenses` da VM. Uma compilação de desenvolvimento sem esses avisos emite um alerta.

## Diagnóstico rápido

| Sintoma | O que conferir |
| --- | --- |
| Comando desconhecido | Confira o caminho do executável. A prévia anterior também usa o número 0.12.0. Procure `astra new` em `astra --help`. |
| Janela bloqueada | Execute o arquivo com `--gui` ou crie o projeto com `--gui`. |
| A janela não aparece | Verifique `tclsh`, Tk 8.6 e a sessão gráfica. |
| Módulo ausente | Entre na raiz, confira `astra list` e restaure com `astra install`. |
| Hash diferente | Compare o arquivo com a versão esperada. Use `update` apenas se a mudança for intencional. |
| A pasta de destino já existe | Escolha outro nome, por exemplo `astra package dist2`. |

## Abas, personalização e paginação

Use `ui.tab(título, campos)` para organizar dados relacionados sem abrir janelas sucessivas. Neste exemplo, preencha o nome em **Cadastro**, passe para **Consulta**, pesquise um cliente e volte à primeira aba. Ao clicar em **Salvar**, a aplicação recebe um único dicionário com os campos das duas abas.

```astra
import astraui as ui

ui.configure(width=620, padding=16, hint_color="#536983", page_size=10)
nome = ui.input("nome", "Nome", placeholder="Nome completo")
cadastro = ui.tab("Cadastro", [nome, ui.input("email", "E-mail", placeholder="voce@exemplo.com")])
ui.add(cadastro, ui.check("ativo", "Ativo", True))
linhas = [[i, f"Cliente {i}"] for i in range(1, 106)]
grade = ui.table("linha", "Clientes", ["Código", "Nome"], linhas, placeholder="Pesquisar clientes")
consulta = ui.tab("Consulta", [ui.local(grade, page_size=5)])
dados = ui.form("Agenda", [cadastro, consulta], "Salvar")
if dados != None:
    print(dados["nome"], dados["linha"])
ui.reset()
```

`ui.configure` define padrões da execução. A janela, a aba e o campo podem sobrescrever os padrões nessa ordem. `ui.local` retorna uma cópia do controle e `ui.reset()` restaura os padrões globais. O texto de orientação desaparece ao receber foco e nunca é salvo como valor. O filtro percorre todas as páginas e a seleção devolve o índice original.

### Como controlar a aparência e a estrutura

| Função | Efeito |
| --- | --- |
| `ui.configure(...)` | Muda os padrões das próximas janelas nesta execução. O que for omitido conserva o valor anterior. |
| `ui.form(..., width=540, padding=12)` | Altera a largura desejada da área de conteúdo e a margem interna apenas nesta janela. |
| `ui.local(campo, caption="Nome social", placeholder="Seu nome")` | Devolve uma cópia com rótulo e dica próprios. Ao copiar abas, a lista de campos é independente. Os objetos de cada campo continuam compartilhados. Guarde ou use o retorno. |
| `ui.local(aba, page_size=15, hint_color="#516774")` | Aplica padrões aos campos dessa aba que ainda não têm valor próprio. |
| `ui.local(campo, visible=False)` | Oculta o campo e o exclui do resultado. Também funciona em uma aba inteira. |
| `ui.add(aba, campo)` | Acrescenta um controle à lista da aba existente. |
| `ui.remove(aba, "email")` | Retira os campos com essa chave da aba existente. |
| `ui.reset()` | Restaura os padrões globais. |

Monte a estrutura antes de chamar `ui.form`. Use somente abas ou somente controles no primeiro nível. As abas não podem ser aninhadas. As chaves dos campos precisam ser únicas mesmo entre abas. As janelas são modais e bloqueiam o código chamador até a confirmação ou o cancelamento.

### Valores aceitos

| Opção | Padrão | Como usar |
| --- | --- | --- |
| `width` | 460 | 320 a 1.920 pixels. A largura é limitada pela tela. |
| `padding` | 18 | 0 a 64 pixels. |
| `placeholder` | Texto vazio | Dica para entrada, senha, texto multilinha e pesquisa em tabela. Use `""` para suprimir a dica herdada. Use `initial` para preencher dados de verdade. |
| `hint_color` | `#637589` | Cor da dica em seis dígitos hexadecimais. |
| `page_size` | 0 | Zero calcula de 4 a 20 linhas por página conforme a altura da tela. Um número de 1 a 200 fixa o tamanho da página. |

### Como a tabela escolhe o resultado

A tabela cria os itens gráficos apenas para a página atual. Os botões levam à primeira, anterior, próxima e última páginas. Os botões indisponíveis ficam desabilitados. O contador indica o intervalo de linhas, o total de correspondências e a posição entre as páginas.

A pesquisa considera todas as colunas e ignora a diferença entre maiúsculas e minúsculas. Digitar ou apagar o filtro volta para a primeira página. A troca de página ou filtro limpa a seleção para evitar confirmar uma linha invisível. Voltar a outra aba conserva os dados. Sem correspondências, a tabela exibe **Nenhum resultado**. Ao confirmar sem seleção, a chave da tabela vale `None`.

O índice começa em zero. No exemplo, pesquise `Cliente 105` e selecione a linha. O código exibido é 105 e o valor recebido em `dados["linha"]` é 104. A expressão `linhas[dados["linha"]]` recupera a linha original depois de conferir que o índice é diferente de `None`.

## Como identificar a revisão do manual

Cada PR da Astra deve registrar aqui ou no capítulo correspondente as mudanças nas funções, no uso e nos limites. O HTML acompanha o código do PR. Uma revisão de manual pode descrever recursos que ainda não chegaram aos instaladores públicos.

O PR #26 inclui a nova biblioteca gráfica, o fluxo de projetos locais, a entrega em pasta, as abas, os placeholders e a paginação. Os instaladores públicos só serão atualizados em entregas críticas. Para reproduzir os exemplos, use um executável da mesma revisão do manual.
