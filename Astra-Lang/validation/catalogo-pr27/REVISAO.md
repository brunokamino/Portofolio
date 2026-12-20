# Revisão do catálogo de pacotes — PR #27

**Registro:** 20/12/2026, 19h45, America/Sao_Paulo (UTC−03:00).

**Base revisada:** `d998cfdfbc537eafa375d74c1046991888772c3d`, branch `astra/catalogo-v1`.

**Escopo:** catálogo de módulos da CLI, cache por projeto, atualização/restauração e validação das bibliotecas opcionais. Continuação do gerenciador de pacotes F7 e da distribuição por projeto da PR #26.

## Melhorias

- `install`, `add`, `update` e `remove` adquirem exclusão por projeto antes de ler o manifesto. Um segundo comando encerra com uma mensagem clara e pode ser repetido quando o primeiro terminar.
- O cache é gravado em um temporário no mesmo diretório, sincronizado e publicado por `rename`. O manifesto é atualizado somente após o conteúdo estar disponível. A execução pode continuar usando a versão anterior durante o download.
- A seleção de outra versão consulta o índice, mas reutiliza o conteúdo local se o hash, tamanho e sintaxe forem válidos. Restaurar a versão já fixada continua funcionando sem rede quando o cache está íntegro.
- A seleção mantém apenas o melhor candidato, evitando uma segunda árvore ordenada de versões. `verify` reutiliza o manifesto já lido em vez de relê-lo para cada pacote. São reduções de trabalho no gerenciador; não representam um novo benchmark de velocidade da VM.

## Correções e reproduções

| Caso observado na base | Resultado após a correção | Regressão automatizada |
| --- | --- | --- |
| Uma atualização de `alpha`, pausada durante o download, apagava do lock a instalação de `beta` concluída em paralelo. | O segundo mutador é rejeitado antes de ler/gravar o manifesto; sua repetição posterior conserva os dois pacotes. | `concurrent_mutations` bloqueia o servidor por evento e verifica as seis entradas de mutação. |
| O nome final do cache era aberto antes de terminar a escrita, permitindo conteúdo parcial após uma falha. | A publicação só ocorre depois da escrita e sincronização do temporário; erros tratados removem temporários. | Os testes verificam preservação do estado e ausência de temporários nos erros cobertos. Queda de energia e falha física de disco não foram simuladas. |
| `install` sem argumentos aceitava um módulo local que escondia o pacote do catálogo. | A restauração rejeita o conflito, como a instalação explícita e a verificação. | `shadow_and_metadata`. |
| `registry:garbage` com cache íntegro passava em `verify` e execução. | A versão e o nome são validados antes de carregar o pacote de catálogo. | `shadow_and_metadata`. |
| `verify` e execução aceitavam cache por link simbólico. | Arquivos e diretórios de cache por link simbólico são recusados, assim como conteúdo alterado. | `cache_integrity`. |
| Voltar a uma versão armazenada tentava baixar novamente o fonte. | A consulta ao índice é seguida pela reutilização do cache validado. | `cached_rollback` remove o fonte do catálogo e confere que somente o índice foi solicitado. |
| Atualizações de versões experimentais podiam atravessar qualquer série `0.x`. | `0.y.z`, com `y > 0`, conserva `y`; `0.0.z` permanece fixada. A partir de `1.0.0`, conserva a série principal. | `compatible_versions`, incluindo comparação numérica e seleção exata. |

`failed_updates` protege a versão anterior contra erros de checksum, sintaxe, JSON, formato de índice, limite de 1 MiB e digest inválido. `local_packages` confere `add`, `update`, restauração e remoção dos módulos locais. Estes dois grupos já passavam na base e continuam protegendo os fluxos existentes.

## Funções e compatibilidade

Os módulos publicados `itertools/1.0.0.astra` e `collections/1.0.0.astra` e seus hashes foram preservados. A revisão verificou os contratos das sete funções: `batched`, `pairwise`, `accumulate`, `chain`, `counter`, `group_by` e `unique`. Há cobertura de vazios, tamanho de lote inválido, floats, saldo inicial, `None`, UTF-8, ordem e referências compartilhadas das linhas agrupadas.

As funções internas novas incluem `UpdateGuard`, `TemporaryFile`, `cached`, `required_cache`, `install_local`, `validate`, `unshadowed`, `compatible`, `check_source`, `available` e `install_locked`. Não há API nova dentro da linguagem, alteração do ASTC ou da VM nesta revisão. Novos projetos ignoram o marcador e os temporários do gerenciador no Git.

## Validação local

Ambiente: Linux x86_64, Rust/Cargo 1.100.1, Python 3.12.16. A base foi compilada e testada em uma cópia separada dos fontes antes das alterações.

| Verificação | Base `d998cfdf` | Revisão |
| --- | --- | --- |
| `cargo build --locked -p astra` | PASS | PASS |
| `cargo test --locked --workspace` | 711 testes, zero falhas | 711 testes, zero falhas |
| `cargo fmt --all -- --check` | PASS | PASS |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` | PASS | PASS |
| `python3 tools/check_registry.py target/debug/astra` | Script original PASS; contratos ampliados também passaram | PASS: sete APIs, ciclo de versões e aplicativo isolado |
| `python3 tools/check_registry_failures.py target/debug/astra` | Reproduz as falhas documentadas | PASS: sete grupos |
| `python3 tools/check_projects.py target/debug/astra` | PASS | PASS |
| `python3 tools/check_workspace.py` e `git diff --check` | — | PASS |

O teste de distribuição copia o aplicativo, remove o projeto, o cache e o catálogo originais e executa o bytecode com o runtime copiado. Ambos os scripts de catálogo também conferem que o executável recebido não foi alterado.

O gate completo `python3 tools/release_check.py` **passou** no código final. Executou os mesmos 711 testes Rust em debug e em release, zero falhas em ambos, além de formatação, Clippy, verificações estruturais, quatro testes do harness de benchmarks e dois testes do adaptador ODBC. Os dois scripts do catálogo passaram também com o binário release.

O gate checou e compilou 32 exemplos, comparou 31 deles em três modos, verificou 22 trechos do guia (21 saídas) e cinco exemplos do guia nativo. O benchmark obrigatório de 21 rodadas foi concluído; esta revisão não usa essas amostras para afirmar um novo ganho da VM. `python3 tools/check_projects.py target/release/astra` também passou. A feature opcional `jit` não foi habilitada neste gate local. A coleta opcional de RSS não executou porque `/usr/bin/time` não está instalado neste ambiente.

## CI e limites

Os dois scripts de catálogo foram integrados ao gate de release. O workflow específico passa a executar também em Windows e macOS, além do Linux. Os resultados locais acima não substituem a execução desses sistemas; confira a execução correspondente ao commit na PR. O teste de links simbólicos informa um `SKIP` específico quando o Windows não fornece a permissão necessária.

- A exclusão usa `astra.lock.busy`, com o identificador do processo. Encerramento abrupto pode deixar o marcador; confirme a ausência de outro comando de pacotes antes de removê-lo. Não há tentativa automática de remover o marcador de outro processo.
- Cache previamente alterado não é reparado silenciosamente. Após conferir o lock e a origem, remova a cópia alterada e restaure a dependência.
- O retorno a uma versão exata diferente ainda consulta o índice. Apenas a restauração de uma versão já fixada e íntegra é totalmente offline.
- A resolução continua usando o lock ao lado do arquivo de entrada; não procura automaticamente a raiz para scripts em subdiretórios.
- O catálogo mantém o limite de 1 MiB por arquivo, não executa hooks e não resolve dependências transitivas. A verificação de integridade não identifica o autor do pacote.
- O requisito Rust declarado pelo workspace não foi alterado. A execução local desta revisão usou Rust 1.100.1, não constitui validação do compilador mínimo 1.74.
- Não foram gerados instaladores nem publicada uma nova versão da linguagem nesta revisão.
