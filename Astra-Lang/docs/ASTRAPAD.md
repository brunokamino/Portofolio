# AstraPad++ · editor experimental

O [aplicativo](../crates/cli/apps/pad.astra) configura os comandos, e [astra.editor](../crates/cli/stdlib/editor.astra) mantém um laço de eventos na VM. A janela, a edição e as caixas de diálogo usam [Tk no Python](../crates/vm/src/automation/editor.py). O canal [Rust](../crates/vm/src/automation/editor.rs) mantém um processo por VM, com mensagens JSON por entrada e saída padrão. Os arquivos abertos permanecem no processo da janela. Um comando Astra recebe a seleção ou o texto inteiro se não houver seleção.

## Início rápido

Nesta branch, na pasta Astra-Lang, use um ambiente com Rust/Cargo, compilador C e Python 3.10 ou posterior com Tk. No Windows, abra AstraPad.cmd ou execute o comando abaixo. O inicializador compila a CLI com o Cargo.lock do projeto.

```powershell
py -3 tools/astrapad.py
```

Em Linux ou macOS, use `python3 tools/astrapad.py`. O ambiente precisa de uma tela gráfica. Se já compilou esta revisão, use `--no-build`. Para habilitar leitura SQLite na janela, acrescente `--allow-db`. A CLI também aceita:

```powershell
$python = py -3 -c "import sys; print(sys.executable)"
.\target\release\astra.exe pad --python "$python" --allow-db
```

A opção pad ativa a interface e o acesso a arquivos. Use somente um interpretador de confiança. Para executar o aplicativo como fonte modificável, substitua pad por `run crates/cli/apps/pad.astra --gui --allow-io`. O executável da CLI precisa incluir esta atualização. O aplicativo não é um instalador independente.

## Fluxo de trabalho

| Ação | Uso |
| --- | --- |
| Criar, abrir, salvar, salvar como, fechar aba | Ctrl+N, Ctrl+O, Ctrl+S, Ctrl+Shift+S, Ctrl+W |
| Copiar, recortar, colar, desfazer e refazer | Atalhos do Tk e menu Editar |
| Busca, substituição e expressões regulares | Ctrl+F ou Ctrl+H. Regex usa a sintaxe de Python. Esc fecha a barra |
| Sugestões | Ctrl+Espaço. Vocabulário da linguagem, palavras do arquivo e nomes da última consulta |
| Executar, verificar, depurar | F5, F6, F7 para arquivo .astra salvo |
| Comparação | Editar → Comparar com aba anterior, com a versão antiga à esquerda |
| Explorar | Arquivo → Abrir pasta, duplo clique para navegar |
| Macros | Comandos Astra → Iniciar, aplicar comandos, parar e repetir sobre outra seleção |
| Dados | Prévia de CSV, CSV para JSON ou XML, JSON para CSV, formato JSON, formato SQL opcional |
| Git e comando local | Estado da branch e execução avulsa de um comando sem shell, no diretório do arquivo |

O depurador usa o modo debug da Astra, com passo por instrução, continuar, parar e avançar até a linha indicada. Comandos externos e programas Python são executados com os privilégios do usuário após confirmação. Não execute conteúdo de origem desconhecida. O painel de saída limita o tempo a cerca de 12 segundos e mostra até 250 mil bytes. Não há terminal interativo completo nem isolamento de processos descendentes.

## Dados de MIS

Selecione uma lista de contratos e escolha Lista IN ou Tabela #Lista. Zeros iniciais são preservados, apóstrofos são duplicados e linhas vazias são ignoradas. Lista IN aceita até mil entradas. A tabela temporária usa blocos de até mil registros por INSERT. São fragmentos T-SQL para revisão. A janela não os envia ao SQL Server.

Com --allow-db, o menu Dados permite escolher um arquivo SQLite para leitura de SELECT ou WITH. A conexão é aberta em modo somente leitura e a consulta tem limite de tempo e tamanho. Até mil linhas de resultado. O histórico guarda as últimas 20 consultas da sessão. Prévia CSV aceita até 10 mil linhas. A exportação cria um arquivo novo. Revise valores iniciados por sinais de fórmula antes de abrir CSV de terceiros no Excel.

Dependências opcionais no mesmo Python: openpyxl para XLSX, sqlparse para formatar em nova aba e tkinterdnd2 para arrastar arquivos. O editor continua funcionando sem elas. Git precisa estar no PATH.

## Criar um comando

```astra
import astra.editor as pad

def limpar(texto):
    return texto.strip()

editor = pad.Editor("Meu editor")
editor.register("Limpar espaços", limpar)
editor.run()
```

Use callbacks confiáveis que recebam e devolvam uma string. O ciclo é síncrono. Mantenha o evento abaixo de 220 mil bytes e a resposta JSON abaixo de 1 MiB. A VM só interpreta comandos do aplicativo. Abrir um arquivo não o executa. Erros fatais da VM podem encerrar a janela. Salve antes de experimentar extensões próprias.

## Limites

- Texto até 8 MiB por arquivo. UTF-8 com ou sem BOM, UTF-16 com BOM e Windows-1252 mediante confirmação. Rejeita dados binários e quebras mistas. Arquivos com conteúdo modificado externamente exigem salvar uma cópia. A verificação por hash não bloqueia acesso concorrente.
- Gravação com arquivo temporário na mesma pasta. Arquivo novo exige suporte a hard links. Arquivos existentes são substituídos, o que pode alterar ACLs, links e outros metadados do arquivo original.
- Realce lexical da área visível para Astra, Python, SQL e JSON. Sugestões não fazem análise semântica. Regex complexa pode bloquear a janela. Não há salvamento automático, recuperação de sessão, edição virtual de arquivos gigantes, árvore completa de símbolos nem marketplace de plugins.
- Os controles gráficos são Tk. A verificação automática Linux usa Xvfb quando disponível. Também se pode executar `python tools/test_pad.py` e, em Linux com tela isolada após compilar release, `python tools/test_pad_session.py`.
