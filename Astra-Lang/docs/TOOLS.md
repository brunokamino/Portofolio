# Ferramentas da Astra 0.9

[Astra 0.12 · F17–F19 — compilador, tipos e orientação a objetos](F17_F19.md)

| Comando | Uso |
| --- | --- |
| `astra repl` | Mantém variáveis, funções e objetos. Termine blocos com uma linha vazia. Use :reset ou :quit. |
| `astra fmt arquivo.astra` | Regrava com quatro espaços por nível e remove espaços finais após conferir os tokens. |
| `astra debug arquivo.astra` | Mostra instrução, linha, profundidade e pilha. Use s para avançar, b 12 para parar na linha 12, c para continuar, q para sair. |
| `astra profile arquivo.astra` | Conta instruções por profundidade e linha e mostra as dez mais frequentes. |
| `astra lsp` | Oferece diagnósticos sintáticos via JSON-RPC em stdio para documentos completos. |
| `astra install vendor/calculos.astra` | Instala um módulo local na pasta .astra-packages e registra caminho e SHA-256 em astra.lock. |
| `astra install` | Reconstitui os módulos com os arquivos locais indicados em astra.lock. Recusa conteúdo diferente. |

No REPL, continue uma expressão depois de um operador ou dentro de delimitadores abertos. O fechamento da expressão envia uma atribuição simples. Para terminar um bloco como `vars:`, envie uma linha vazia depois da última declaração.

No REPL, erros de execução reiniciam a sessão. Cada envio recompila o histórico e executa apenas o trecho novo. Há limite de um milhão de instruções e cem mil objetos por envio. Imports nativos funcionam. Para importar arquivos locais use o comando run.

Mantenha o arquivo de entrada, o lock e a pasta de instalação no mesmo diretório. Módulos nativos e arquivos locais têm prioridade. O instalador aceita módulos individuais e não executa scripts de instalação.

Para experimentar a extensão no VS Code, copie a pasta editors/vscode para a pasta de extensões do usuário, renomeie para brunokamino.astra-language-0.12.0 e reinicie o editor. Configure astra.executable com o caminho do binário se necessário. Ative apenas em espaços de trabalho confiáveis. A extensão oferece diagnósticos durante a edição.

## 0.9

`astra run programa.astra --stats 2>vm.log` grava os contadores da VM principal em stderr. O campo `specialized` conta instruções lógicas no caminho especializado. Use `--no-specialize` para comparar o mesmo programa com a execução genérica. O depurador, o perfilador e a execução com limite de passos usam a execução genérica.
