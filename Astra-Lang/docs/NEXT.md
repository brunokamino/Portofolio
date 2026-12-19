# Próxima versão experimental da Astra

Esta branch parte da 0.12.0. Não há instalador novo nem alteração da versão publicada. Compile na raiz de Astra-Lang com Rust, Cargo e compilador C disponíveis.

```sh
cargo build --locked --release
./target/release/astra run examples/relatorio_next.astra --types --allow-db
```

No Windows, use `target\release\astra.exe`. Abaixo, astra representa esse binário no PATH.

## Consulta de pagamentos por carteira

[Programa completo](../examples/relatorio_next.astra). O teste inclui dois títulos ADM e três pagamentos elegíveis. A saída é ADM 2 600 e depois 1. COUNT DISTINCT conta cada título uma vez e SUM mantém todos os pagamentos. Os valores são centavos.

```astra
from astra.query import Query
q = Query("pagos").field("id", "titulo")
q.metric("SUM", "valor", "total").where("valor", ">=", 100)
q.group_by("id").having("SUM", "valor", ">", 200)
q.order_by("total", "DESC").order_by("id")
print(q.plan())
```

A instância é mutável. plan devolve SQL e valores em separado. fetch recebe conexão SQLite, limite (padrão 1000, máximo 10000) e deslocamento (padrão 0). Para paginar, use ordenação única e uma leitura consistente. O limite nativo de 100 mil células continua valendo. O SQLite escolhe o plano físico. Não existe escolha automática entre banco e memória.

- join recebe tabela, colunas de igualdade e tipo INNER, LEFT ou FULL. cte incorpora o plano de outra consulta no momento da chamada.
- metric e having admitem COUNT, COUNT_DISTINCT, SUM, MIN, MAX e AVG. row_number recebe a coluna de partição, a de ordenação e o nome de saída.
- Passe identificadores simples ou tabela.coluna. Os valores são parâmetros. Não modifique os campos internos do gerador com texto recebido de terceiros. A biblioteca não é uma caixa de isolamento.
- Esta API usa métodos. Não introduz a sintaxe literal de joins no parser nem um decorador de mapeamento automático. Para tabelas mapeadas, use [Table e Column](OBJETOS32.md).

## Dados e automações

O módulo astra.dataframe contém DataFrame(rows), filter(predicado), project(campos), column(nome), drop_duplicates(chave) e numeric(campos). Linhas são dicionários compartilhados, e a deduplicação preserva a primeira ocorrência. numeric materializa colunas numéricas imutáveis em AstraNum e fornece total, dot e nbytes. Outros campos permanecem em linhas. visit_csv(caminho, separador, tamanho, função) entrega cada lote bruto, incluindo o cabeçalho no primeiro lote, e retorna o número de registros. Não retenha os lotes para limitar o consumo de memória. O arquivo Excel não passa por esse leitor CSV.

A VM usa bytes compactos e expande sob demanda para consumidores antigos. Funções locais simples aceitam um único return, sem parâmetros opcionais, anotações, decoradores ou recursão própria. A captura segue a de lambda no momento de criação. Não há captura geral de variáveis por referência.

## Projetos

```sh
astra new vendas
cd vendas
astra test
astra build --release
astra run main.astc
astra build --exe
```

- new cria um diretório novo com main.astra, test_main.astra e vendor. test descobre test_*.astra no diretório atual, em ordem, e executa processos separados com --types e sem permissões adicionais. astra.test expõe equal e check.
- Coloque um módulo em vendor e use `astra add vendor/modulo.astra`. update relê os arquivos locais e atualiza hashes. install restaura o conteúdo fixado em astra.lock. Não há catálogo remoto ou resolução semântica de versões.
- build --release verifica tipos e gera ASTC. --exe embute o runtime da máquina e o ASTC em um arquivo novo main.exe no Windows ou main.app no Linux. É um arquivo executável, sem compilação cruzada. A execução preserva as permissões da CLI. Use -- antes dos argumentos da aplicação. Distribuição assinada e macOS não validados. Bibliotecas Python opcionais não entram no pacote.
- A pasta [editor/vscode](../editor/vscode) contém uma extensão local com coloração e ações de execução, verificação, compilação, testes e perfil. Abra como extensão em desenvolvimento no VS Code, configure astra.executable e use um projeto confiável. O servidor astra lsp tem diagnósticos e sugestões básicas. A extensão usa comandos de processo, sem cliente LSP próprio.

## Experimento JIT e AOT

Linux com Python 3 e GCC ou Clang. Só compile programas confiáveis. O compilador auxiliar lê ASTC 9, aceita uma função inteira simples com 1 a 8 argumentos e até 512 instruções. Usa soma, subtração, multiplicação e negação com overflow verificado. Não use --types ou --release neste exemplo, pois instruções adicionais de verificação ficam fora do subconjunto.

```sh
astra build examples/kernel_next.astra
python tools/astra_kernel.py examples/kernel_next.astc revenue 3 4
python tools/astra_kernel.py examples/kernel_next.astc revenue --exe revenue
./revenue 3 4
```

O resultado é 17. Kernel compila no primeiro uso e reutiliza a função enquanto o objeto Python existir. A opção --exe produz um executável nativo só para a função escolhida. A VM principal não compila automaticamente laços quentes. Não há conclusão de desempenho para este experimento.

## Ponte opcional e demonstração MIS

[Programa de demonstração](../demos/mis.astra). Use um interpretador de confiança com Tk e instale openpyxl e reportlab nesse mesmo ambiente para os botões de exportação. A janela mostra o risco após deduplicação de contratos. Cada botão fecha a janela e grava uma saída nova no diretório atual. Não sobrescreve arquivos existentes.

```sh
astra run demos/mis.astra --python /caminho/absoluto/python --gui --allow-io
```

--python ativa um subprocesso isolado com -I por chamada. Há custo de inicialização e cópia em JSON, com até 1 MiB por mensagem. A ponte não aceita código livre nem importa arbitrariamente pacotes. Use arquivos e ambientes confiáveis. Os limites de CPU e memória da VM não abrangem o subprocesso, o sistema operacional nem pacotes externos. A função os.bridge exige uma VM atualizada. As novas bibliotecas têm precedência sobre arquivos locais homônimos.

| Módulo | Recursos | Dependências adicionais |
|---|---|---|
| astra.excel | read(path, sheet, start, count) e write(path, rows). Ler valores salvos de XLSX/XLSM com cabeçalhos textuais únicos. Primeira linha de dados 2. Gravar XLSX novo, sem preservar macros ou formatos | --python, --allow-io e openpyxl |
| astra.dataframe | read_excel e to_excel delegam à ponte. O padrão lê até mil linhas. Para continuar, avance start explicitamente | Mesmas de excel para planilhas |
| astra.sqlserver | query(plano) executa SELECT TOP parametrizado com campos e filtros de astra.orm.sqlserver_request | --python, --allow-db, --allow-net, pyodbc, driver ODBC e ASTRA_ODBC local. Não inclua segredos no fonte. Sem validação em banco real |
| astra.python | version, dot e group_sum | --python, NumPy para dot e Pandas para group_sum |
| astra.ui | window, title, field, button, table e bars. Controles declarativos em lista, resposta com action e values | --python, --gui e Tk |
| astra.pdf | write(path, lines) gera PDF de texto simples, sem quebra de linhas longas | --python, --allow-io e reportlab |
| astra.mail | draft gera texto de mensagem. Não envia | --python |
| astra.web | serve_once(port, dados) atende uma solicitação GET em 127.0.0.1, espera até 30 segundos. Não exponha dados sensíveis | --python e --allow-net |
| astra.scheduler | sleep e after com espera bloqueante de até 60 segundos | --python |
| astra.process | pid retorna o processo pai do interpretador | --python |
| astra.parallel | squares via asyncio e sha256_files com até quatro leituras simultâneas e 256 caminhos | --python e --allow-io para arquivos |
| astra.bigint | calculate(a, op, b) com inteiros em texto e resultado em texto. Operações +, -, *, // e % sob os limites do Python | --python |
| astra.config | read e write de configuração JSON | --allow-io |
| astra.ai | linear_fit e predict, regressão linear simples local | Nenhum serviço ou modelo externo |

## Validação e escopo restante

Execute `python tools/release_check.py` e `python tools/test_bridge.py -v`. A segunda suíte sinaliza como ignorados testes de pacotes opcionais ausentes. A verificação da demo MIS é de compilação. O teste de pacote executável pula macOS.

Ainda faltam JIT integrado à VM, AOT geral, inteiros arbitrários como tipo nativo, análise estática ampla, otimização vetorial automática, closures gerais, async/await na sintaxe, DataFrame colunar completo, importação Python livre, SQL Server nativo, ORM automático por decorador, UI com ciclo de eventos e data, serviço web persistente, catálogo de pacotes, IDE completa e homologação da versão estável.
