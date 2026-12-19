# F30 · Leitura e escrita binárias em fluxo

Registro iniciado em 19/12/2026, 16h44 de Brasília (UTC−03).

## Ponto de partida

- Branch `astra/f29-f35-native`, commit `6cc3367e7d49dfca0980e12a7eb0ed4ba217f02b`.
- [PR #9](https://github.com/brunokamino/Portofolio/pull/9), ainda em rascunho na consulta inicial.
- [CI do commit-base](https://github.com/brunokamino/Portofolio/actions/runs/50525247757): conclusão success, consultada pelo conector GitHub.
- Alterações isoladas para evitar interferência com o trabalho anterior.

## Entrega

Quatro funções de I/O binário sem novas dependências. Limite de 65.536 bytes
por transferência, cobrança de passos, checagem de permissões e
identificadores de recursos compartilhados com texto, CSV e SQLite.
Leitura parcial e EOF usam o tipo bytes; falha de leitura invalida o recurso.
A gravação valida parâmetros e orçamento antes de abrir o arquivo.
As funções não garantem escrita atômica.

## Validação

- Revisão estática: integração na enumeração de funções, roteamento do
  módulo Io, uso da estrutura de recursos e teste de ida e volta ASTC.
- Quatro casos de integração adicionados: cópia binária acima de 1 MiB,
  valores 0/128/255 e EOF, limites e tipos de leitores, permissão e orçamento,
  e preservação do destino quando a escrita recebe tipo incorreto.
- Compilação, rustfmt, Clippy, testes locais e benchmarks novos: **não
  executados**. Ambiente desta sessão sem Cargo/rustc e sem acesso de rede
  direto ao GitHub. A validação depende do CI do novo commit.
- Sem alegação de desempenho medido, revisão independente ou aprovação de
  release. O tipo bytes ainda ocupa uma entrada Value por byte.

## Pendências

Validar em Linux, Windows e macOS, medir RSS/tempo em arquivos de 1 GiB
ou mais, avaliar buffers compactos, codificações e escrita atômica.
Não houve implementação nova de SQL Server/ODBC nesta etapa.
