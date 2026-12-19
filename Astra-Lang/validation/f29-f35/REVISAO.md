# Revisão de bibliotecas nativas · 19/12/2026

Horários de Brasília, UTC−03. Linux x86_64. Base F28. Entrega parcial de F29–F32, F35, F40 e F45. Consulte o [roadmap integral](../../docs/ROADMAP.md) e o [guia das APIs](../../docs/NATIVAS.md).

| Hora | Alterações e verificações |
|---|---|
| 15h24–15h27 | Reproduzidas duas falhas na F28. Com 90 mil registros de 30 bytes a leitura falhava em 1 MiB. Com 90 mil registros de 4 bytes o CSV excedia 100 mil campos. |
| 15h27–15h30 | Registro de 43 funções, 10 módulos novos e três estendidos. Leitura integral configurável e por lotes, SQLite, rede, calendário, decimal, IP, tokens e autenticação. Checagem de tipos parametrizados e novos erros. |
| 15h30–15h33 | Revisão de compatibilidade. rusqlite 0.37 e 0.32 encontraram sintaxe incompatível com Rust 1.74 na cadeia de compilação. O lock usa rusqlite 0.31.0, SQLite incorporado 3.45.0 e ahash 0.8.11. Reduzido o paralelismo após o sistema encerrar o linker durante builds simultâneos. |
| 15h32–15h34 | Conferidas permissões, operações SQL parametrizadas, commit, rollback, persistência de BLOB, limite de passos, hash conhecido, HMAC, HTTP local e fronteiras da CLI. Corrigido teste que esperava a mesma mensagem para URL malformada e esquema bloqueado. |
| 15h34–15h36 | Revisão do leitor após registro grande demais. A primeira execução 1.74 com a VM anterior ainda aceitou nova leitura. O leitor agora é invalidado ao falhar. Atualizados empacotamento de licenças com nomes em minúsculas, exemplos e roteiro F29–F49. |
| 15h36–15h37 | Ensaio de 1,2 GB transferido do temporário sem espaço para target. Repetidas as suítes com o código final, incluindo teste de invalidação. Conferidos manual, exemplos e ZIP local. |

## Validação local

- `python tools/release_check.py` com Rust 1.100.1, `CARGO_BUILD_JOBS=2` e `CARGO_PROFILE_DEV_DEBUG=0`. Formatação, Clippy com avisos fatais, validação de dependências e três testes da ferramenta de benchmark passaram. **657 testes Rust por perfil**, debug e release, zero falhas e zero ignorados. São 14 testes novos em [native29.rs](../../crates/cli/tests/native29.rs).
- `cargo +1.74.0 --config /tmp/v30.toml test -j1 --locked --offline --workspace --target-dir /tmp/target174` passou nos mesmos 657 testes. A configuração temporária foi produzida por `cargo vendor --locked /tmp/vendor30 > /tmp/v30.toml`.
- 27 exemplos compilados, 26 com saída comparada em três modos. 22 trechos do guia principal checados e 21 saídas verificadas. A interface gráfica exige validação visual. Três exemplos do guia nativo executados com permissões separadas e servidor local em porta dinâmica.
- `python tools/package_release.py --out /tmp/pkg29` gerou e releu o ZIP Linux de desenvolvimento. O binário release cresceu de 4.985.624 para 9.882.424 bytes. Avaliar recursos opcionais e revisar distribuição antes da próxima versão pública.

## CSV sintético

Execute `python tools/stress/files29.py` em Linux após compilar em release. Inclua como argumento o caminho do binário anterior para reproduzir as duas falhas. A medição por wait4 inclui criação do processo e execução do programa. A preparação do arquivo ocorre antes da medição. [Saída bruta com caminhos temporários abreviados](files-linux.txt).

| Registros | Bytes | Operação | Tempo de parede em ms | Pico RSS em KiB |
|---:|---:|---|---:|---:|
| 90.000 | 2.700.000 | Leitura integral + loads | 132,575 | 40.180 |
| 90.000 | 2.700.000 | Lotes | 24,082 | 5.572 |
| 1.000.000 | 30.000.000 | Lotes | 193,235 | 5.356 |
| 10.000.000 | 300.000.000 | Lotes | 2.082,001 | 5.700 |
| 40.000.000 | 1.200.000.000 | Lotes | 10.138,482 | 5.504 |
| 40.000.000 | 1.200.000.000 | Apenas count | 1.911,747 | 3.652 |

Uma amostra por caso na rodada final. Lotes materializam até mil registros por chamada e somam os comprimentos. count só valida e conta registros. O arquivo contém três campos curtos repetidos. Não há agregação de negócio, comparação com Python nem garantia de desempenho com outros dados.

## Pendências

Validar Windows e macOS nativos, HTTPS com serviços e certificados reais, auditoria de dependências e atualização do SQLite antes de produção. Não executar SQL ou código de terceiros sem isolamento. A VM não limita toda a memória interna do SQLite. SQL Server, ODBC, pool, grandes resultados paginados automaticamente e servidor web seguem no roadmap. A CI remota deve ser conferida pelo PR.

### Revisão da CI às 15h39 de 19/12/2026 (Brasília)

O primeiro workflow do PR 9 falhou nos testes de benchmark de macOS e Windows. Reproduzidas as duas falhas no Linux usando TMPDIR com link simbólico. O simulador comparava o caminho temporário original ao caminho resolvido pelo benchmark. A raiz do teste agora usa Path.resolve(). Repetição no mesmo diretório com alias resultou em 3 de 3 testes aprovados, mantendo a detecção de saída incorreta e regressão de tempo.

### Revisão da CI às 15h42 de 19/12/2026 (Brasília)

A segunda execução passou pelos benchmarks. No macOS o teste de aninhamento excessivo estourou a pilha do parser em debug. O lexer agora recusa antecipadamente profundidades acima de 64 em blocos e delimitadores, mantendo a guarda recursiva. No Windows o instalador comparava um caminho canônico com uma raiz sem normalização. Ambos passam por canonicalize. O formatador preserva CRLF uniforme. Os oito testes de comandos passaram em Linux. Com 1 MiB de pilha aplicado à compilação o próprio rustc falhou, portanto o teste de profundidade foi executado no binário de teste já compilado com RUST_MIN_STACK=1048576 e passou. A suíte debug completa passou.
