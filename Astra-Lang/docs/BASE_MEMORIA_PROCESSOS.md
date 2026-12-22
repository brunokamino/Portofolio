# Astra · Memória, processos nativos e compilação

Registro de 21/12/2026, 22h17 de Brasília. Referência de produto em `3d91976`. O PR #29 trata da Base F37–F40 em uma branch independente. As propostas abaixo preservam a numeração do roteiro de produto. Os números Base F41–F50 são os da revisão de memória e não atribuem conclusão às propostas.

## Decisão inicial

Medir primeiro o custo de cada fase. Para arquivos grandes, começar pela retenção de tokens. Para cálculos, comparar execução sequencial e threads antes de pagar a inicialização de processos. Reservar processos para isolamento ou tarefas suficientemente grandes. Um processo por linha seria uma escolha ruim para testar processamento em lote.

## Registro das melhorias propostas

| Etapa | Implementação a avaliar | Critério |
|---|---|---|
| Base F41.1 | Medir registradores ativos, bytes por plano, alocações, realocações, buffers retidos e pico de memória por VM. | Comparação com telemetria desligada e amostrada. |
| F41.2 | Calcular o último uso de argumentos e temporários em cada plano, incluindo leituras repetidas. | Nunca sobrescrever entrada que será usada novamente. |
| F41.3 | Reciclar registradores mortos e registrar o pico de posições simultâneas. | Conferir argumentos repetidos, subtração, módulo, overflow e retorno direto. |
| F41.4 | Comparar instrução compacta de quatro bytes com constantes em tabela separada. Medir o plano inteiro. | Verificar índices, resultado e custo de decodificação. Manter ASTC estável. |
| F41.5 | Reutilizar a área temporária float como já se faz com inteiros. Testar se o compilador elimina a inicialização antes de mudar o layout. | Nenhuma leitura sem escrita anterior. Preservar as regras de não finitos. |
| F41.6 | Agrupar frames por capacidade de 8, 16, 32, 64, 128 e maiores. Orçamento global em bytes, limpeza de referências e descarte de buffers ociosos. | Testar recursão, exceções, geradores e GC frequente. |
| F41.7 | Compartilhar análise de vida e representação intermediária com o JIT. Preservar valores SSA no Cranelift e deixar a alocação física ao backend. | Comparar VM normal, especializada e JIT. |
| F41.8 | Estresse com planos curtos, classes, matrizes, profundidades variadas e misturas de tipos. | Medir tempo, RSS, bytes retidos e regressões funcionais. |
| Base F42 | Contadores saturados por local de alocação, média móvel, pico, realocações, sobrevivência, estabilidade de tipo e escapes. | Amostrar com orçamento por VM e histerese. Evitar dados pessoais e valores de usuário nos perfis. |
| Base F43 | Inferir tipos com observações locais, especializar inteiros e floats, voltar ao caminho genérico quando a hipótese falhar. | Preservar exceções e estado sem repetir efeitos. Desativar especializações instáveis. |
| Base F44 | Inferir comprimento de range e reservar capacidade para append previsível. Para tamanho incerto usar histórico limitado e retificar a estimativa. | Reserva falível com aritmética verificada. Não assumir que filtros manterão todas as linhas. |
| Base F45 | Analisar escape e substituir campos de objetos locais por escalares. Expandir o caso restrito de construtor seguido de leitura. | Manter identidade, alias, setters, exceções e efeitos de construtores. |
| Base F46 | Ajustar frequência de GC jovem e completo conforme taxa de criação, sobrevivência, tempo de pausa, bytes recuperados e pressão. | Limites do usuário prevalecem. Reduzir pools sob pressão sem oscilar entre coletas. |
| Base F47 | Listas homogêneas de i64, f64, booleanos compactados, textos com dicionário, bitmap de nulos e armazenamento colunar. Avaliar i32 com ampliação segura e Decimal separado. | Ampliar para Value sem invalidar referências, iteração ou mutações. Medir antes de integrar Arrow e Parquet. |
| Base F48 | Estender o pool de frames a buffers de dados, com limites por tamanho, VM e conjunto de workers. | Contabilizar capacidade, descartar alocações desproporcionais e limitar retenção após picos. |
| Base F49 | Cache de planos sob demanda, priorização por frequência e custo, propagação de constantes e eliminação de código morto comprovadamente puro. | Não suprimir erros, alterar ordem de avaliação nem contornar orçamentos. |
| Base F50 | Otimização guiada por perfil, comparação com execução sem perfil e opção de desligar. | Versionar os perfis pelo código e pela VM. Descartar perfis incompatíveis. |

Como continuidade do roteiro anterior, preservar também as propostas de representação intermediária comum, cursores e processamento incremental, motor colunar, interface de drivers com prioridade para SQL Server, vetorização e validação de arquivos grandes. No ORM, estudar conversão em blocos sob o mesmo savepoint, com validação e rollback integral.

**Hipóteses de medição, sem promessa de ganho.** Reduzir memória de planos em 30–60%, posições virtuais em 20–50%, retenção do pool em 20–40%, memória de listas numéricas em 50–75%, realocações previsíveis em 50–90%, alocações temporárias em 20–60% e tempo de GC em 15–40%. Avaliar aceleração de 5–20% em expressões especializadas e 10–35% em cargas de objetos. Buscar custo de telemetria menor que 2%. Medir cada indicador separadamente com dados reais. Nenhuma regressão funcional é aceitável.

## Barramento, hierarquia e buffers

A VM pode controlar layout, ordem de acesso, quantidade de bytes em trânsito e concorrência. O controlador físico de memória e a CPU administram os canais e caches. O programa não escolhe em qual cache uma linha permanecerá. Uma fila de buffers entre módulos é um mecanismo de software distinto do barramento físico.

| Camada | Evidência no código e experimento |
|---|---|
| Registradores | `registers.rs` limita o plano a 32 posições. `quick.rs` mantém 256 bytes de scratch inteiro e usa um vetor local fixo para float. Reciclar posições reduz pressão virtual. O vetor fixo continuará com o mesmo tamanho enquanto seu layout permanecer igual. |
| L1 e L2 | `heap/astranum/kernel.rs` trabalha em blocos de 16 linhas e particiona a saída por linhas. Comparar blocos de 4, 8, 16 e 32 e subdivisão por colunas para matrizes largas. Medir a área simultânea dos dois operandos e da saída. Preservar a ordem da soma. |
| Cache compartilhado | Evitar contador global atualizado a cada elemento. Usar acumuladores por worker, redução ordenada e medir falsa partilha nas bordas antes de adicionar padding. |
| RAM | Separar buffers contíguos de números, dados textuais e metadados. Evitar materialização completa no envio. Somar bytes em filas, lotes em execução, resultados pendentes e buffers ociosos. |
| Entre processos | Começar com pipes limitados e mensagens com versão e comprimento. Para entradas grandes e imutáveis, comparar mapeamento somente leitura com cópia explícita. Usar offsets verificados, sem ponteiros, IDs do heap, credenciais ou conexões herdadas. |
| Arquivos e armazenamento | Comparar leitura em blocos com memória mapeada para arquivos grandes e estáveis. Medir faltas de página e separar cache frio de quente. Manter alternativa de leitura convencional. |

### Como testar saturação

1. Separar uma carga limitada por cálculo, como a soma em registradores, de uma carga que percorre vetores maiores que o último cache. O teste atual cobre a primeira hipótese com um laço na VM e não mede a largura de banda.
2. Repetir com 1, 2, 4 e, quando disponível, 8 workers. Variar o bloco por estágio entre 64 KiB, 256 KiB, 1 MiB e 4 MiB. São parâmetros de experimento.
3. Medir bytes úteis lidos e gravados por segundo, tempo total, tempo de fila, cópias, RSS por processo e memória compartilhada proporcional quando disponível. O tráfego útil não mede diretamente o barramento físico. Usar contadores de hardware somente quando disponíveis e permitidos.
4. Se dobrar workers elevar a memória e não melhorar a vazão além do ruído, selecionar a menor concorrência equivalente. Repetir com afinidade padrão antes de testar NUMA em máquinas com vários nós.

### Pipeline proposto

Leitor → fila limitada → transformadores → redução ordenada → escritor. Começar com dois buffers por estágio para sobrepor leitura e cálculo. Um produtor espera quando não há crédito em bytes. Cada bloco recebe número de sequência e propriedade exclusiva. O consumidor devolve o crédito após liberar o bloco. Limitar também a janela de reordenação e reservar espaço para o próximo resultado esperado, evitando impasse quando um bloco inicial demora.

Em cancelamento ou erro, fechar as filas, acordar produtores, recolher filhos e liberar mapeamentos. Para bancos, o escritor detém a conexão e decide a transação. Não compartilhar handles da VM entre processos. Um pool nativo deve impor um teto global de concorrência para impedir que cada processo crie outro conjunto completo de threads.

## Refatoração do lexer e parser

A referência é `crates/syntax/src`. A meta inicial é reduzir a memória simultânea preservando a gramática e a qualidade das mensagens.

1. **Medir o caminho atual.** A CLI em `crates/cli/src/main.rs` usa `read_to_string`, chama `parse_pages`, solta o fonte, descobre imports nas páginas e chama `compile_pages`. Instrumentar separadamente leitura, lexing, parsing, imports, compilação e verificação. Registrar bytes de fonte, tokens vivos, páginas vivas e pico de RSS.
2. **Lexer incremental.** Em `lexer.rs`, `scan` já tem caminho ASCII e reutiliza um vetor de caracteres Unicode. Separar o estado de indentação, delimitadores, continuação, consultas e posição do emissor de tokens. Permitir que o REPL consulte incompletude sem reconstruir todos os tokens a cada linha. Manter `lex` como adaptador compatível.
3. **Representação textual.** Comparar o vetor Unicode atual com `char_indices` e fatias por offset UTF-8. Preservar colunas em escalares Unicode e pares CRLF. Manter texto próprio para strings com escapes e símbolos internados por compilação para nomes repetidos. Fatias não podem reter um arquivo inteiro após a liberação da página.
4. **Cursor do parser.** Em `parser.rs`, `advance` já move os textos via `mem::take`. Centralizar avanço, token anterior e antecipação. Tratar a busca até a quebra lógica em `match` e a busca sensível à profundidade em `parser/extended.rs::has_fallback`. Dois tokens de antecipação não bastam para esses casos. Avaliar metadados da linha lógica e impor um orçamento explícito para linhas gigantes.
5. **Páginas realmente incrementais.** Hoje `parse_pages` materializa os tokens, compacta o vetor e acumula todas as páginas com até 256 comandos de topo em cada uma. Uma função extensa ainda pode dominar a memória. Expor produtor falível de páginas. Resolver primeiro a dependência de `load_modules` com uma passagem leve para imports ou pré-índice. Comparar o custo da leitura dupla com a economia de memória e preservar ordem dos diagnósticos e inicialização de módulos.
6. **Modularização.** Separar declarações, blocos, expressões por precedência, chamadas, índices e interpolação, mantendo os módulos de dados e extensões. Em f-strings, medir a reanálise de cada campo e preservar posições exatas. Testar uma arena por página com índices somente se o perfil mostrar custo relevante dos Box na AST.
7. **Paralelismo do compilador.** Priorizar módulos independentes após descobrir dependências. Manter resolução de nomes e emissão em ordem determinística. Evitar dividir o arquivo por linhas arbitrárias, pois indentação, continuação e expressões atravessam fronteiras.

### Validação antes da troca

Comparar lexer e parser atual e candidato sobre os mesmos arquivos. Exigir equivalência de tokens, AST, ASTC determinístico, resultados e primeiro diagnóstico com linha e coluna. Cobrir Unicode, acentos, emojis em strings, CRLF, escapes, entradas incompletas do REPL, consultas, f-strings, `match`, `attempt/fallback`, imports cíclicos, arquivos malformados e limites de profundidade. Incluir fronteiras de 255, 256 e 257 comandos, blocos aninhados e uma única linha lógica enorme. Medir mediana e p95 após aquecimento em entradas pequenas e grandes e manter o caminho anterior até validar a substituição.

## Laboratório de processos nativos

Na raiz de Astra-Lang, executar `cargo test --locked --release -p astra --test native_process_lab -- --nocapture`.

O teste Rust usa o próprio executável de teste como filho, abre os processos antes da distribuição e envia uma imagem ASTC por pipe a cada um. Cada filho decodifica o programa e cria sua própria VM com limites de passos, chamadas, objetos e arrays. A resposta contém PID e soma. A referência calcula a soma dos quadrados de 0 até 119.999. São comparadas partições idênticas em sequência, threads nativas e processos separados.

Os tempos incluem decodificação e criação das VMs. O modo processo inclui criação de processos, harness de teste e comunicação. A compilação das imagens fica fora do cronômetro. O limite de passos desativa a especialização rápida. Há uma amostra por configuração e nenhum critério de velocidade para aprovar o teste. O objetivo é verificar isolamento de processos e equivalência dos resultados.

Antes de oferecer um modo de execução público, projetar pool persistente com tempo limite, cancelamento, limites globais, validação do protocolo, tratamento de filho encerrado, ausência de permissões herdadas por padrão e coleta de todos os filhos em falhas. Testar custos de inicialização, serialização e memória total. O experimento não modifica a sintaxe nem o comportamento atual de `parallel for`.

### Primeira observação em Linux

[GitHub Actions, job 157264172959](https://github.com/brunokamino/Portofolio/actions/runs/50943205480/job/157264172959), commit `b3fcce7`. Uma medição release por configuração, em milissegundos. O modo sequencial executa as mesmas partições uma após a outra.

| Partições | Sequencial | Threads Rust | Processos Rust |
|---:|---:|---:|---:|
| 1 | 15,507 | 15,535 | 17,115 |
| 2 | 15,428 | 7,858 | 9,550 |
| 4 | 15,438 | 4,786 | 7,134 |

O resultado foi 575.992.800.020.000 em todos os modos. Os quatro PIDs da última linha foram 8712, 8713, 8714 e 8715. Os testes em debug e release passaram. A execução em quatro processos levou menos tempo que a sequência e mais que as quatro threads nesta amostra. Esse resultado não isola o custo do IPC nem representa uma média. Medir também cargas de memória e tarefas longas antes de escolher um padrão.
