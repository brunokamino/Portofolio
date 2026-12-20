# Guia de projetos e janelas

Esta é a prévia do PR #26. Os comandos novos exigem uma compilação desse PR. A prévia distribuída no PR #25 ainda não os reconhece.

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
| `ui.input(key, caption, initial="")` | Texto de uma linha. Identificadores como "0012" mantêm os zeros. |
| `ui.password(key, caption)` | Mascara a digitação. O resultado é texto simples em memória. Evite imprimir ou registrar o campo. |
| `ui.text(key, caption, initial="")` | Texto com múltiplas linhas. |
| `ui.check(key, caption, checked=False)` | Retorna `True` ou `False`. |
| `ui.select(key, caption, options, initial=None)` | Lista de 1 a 500 textos. Começa na primeira opção ou na opção inicial informada. |
| `ui.table(key, caption, headers, rows)` | Tabela com filtro. Retorna índice da linha original a partir de zero ou `None`. |
| `ui.choose(title, headers, rows)` | Devolve a linha completa selecionada ou `None`. |
| `ui.ask(title, caption, initial="")` | Solicita uma resposta de uma linha. |
| `ui.message(title, caption)` | Apresenta um aviso e aguarda o fechamento. |
| `ui.confirm(title, caption)` | Devolve verdadeiro somente se a ação for confirmada. |

Esc cancela. Ctrl+Enter confirma. Enter confirma em campos de uma linha. O X da janela cancela. Cada formulário aceita até 64 controles e cada chave precisa ser única. A especificação e a resposta em JSON têm limite individual de 1 MiB.

## Pesquisa de dados em tabela

```astra
import astraui as ui

linhas = [["ADM", 125, 38], ["Solar", 96, 31], ["CL", 115, 41]]
item = ui.choose("Produção por carteira", ["Carteira", "Discagens", "Atendidas"], linhas)
if item != None:
    ui.message(item[0], f"Atendidas: {item[2]}")
```

Digite parte do nome de uma carteira, selecione uma linha e confirme. O filtro ignora maiúsculas e minúsculas. Duplo clique em uma linha confirma o formulário. Cada linha deve ter o mesmo número de células que o cabeçalho. Use texto, números, booleanos ou `None`. O limite é de 16 colunas e 2.000 linhas por tabela, dentro do limite total do formulário. Para grandes consultas, envie apenas a página visível.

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

Os módulos são arquivos individuais dentro do projeto. A resolução é local. Ainda não há catálogo remoto nem resolução automática de versões transitivas.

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
