# Base F51–F62 · Execução e compilação

Registro de 21/12/2026 às 22h41 de Brasília. Continuação do laboratório do PR #30, sem depender do PR #29. A numeração identifica a trilha de manutenção da Base. As fases de produto permanecem no roadmap.

## Operação

Na raiz de Astra-Lang execute `cargo build --locked --release -p astra`. Com o executável no PATH:

```sh
astra check programa.astra --stream --types
astra build programa.astra --stream
astra run programa.astra --stream --stats
astra batch --workers 2 --stats primeiro.astra segundo.astra terceiro.astc
```

Use `batch` para trabalhos independentes. Cada entrada inicia uma VM nova, inclusive quando o mesmo processo atende várias tarefas. A ordem dos resultados segue os argumentos. O lote respeita janelas. Se uma tarefa falha, a janela atual não publica resultados e as anteriores permanecem na saída. Um lote sem arquivos, uma extensão desconhecida ou um número de processos fora de 1 a 4 gera erro. Não há shell nem comando do usuário no lançamento do filho.

## Recursos e limites

| Fase | Comportamento desta versão |
|---|---|
| F51 | Pool persistente durante um comando, com até quatro filhos. O pai cria o próprio executável, envia imagens ASTC, aguarda a resposta e recolhe os filhos ao sair. Limite de 60 segundos por troca após compilar a entrada. |
| F52 | Um conjunto de buffers por processo e por slot. Reutilização de capacidade até 256 KiB, saída máxima de 1 MiB por tarefa e no máximo uma solicitação pendente por filho. |
| F53 | Linux tenta memfd a partir de 64 KiB. O pai escreve a imagem e sela contra escrita, expansão e truncamento. O filho verifica os selos e o comprimento, mapeia somente para leitura e confirma a escolha. Outros sistemas e falhas de negociação usam pipes. O transporte ainda copia para o memfd e o decoder constrói o programa. |
| F54 | AstraNum processa painéis de até 16 linhas, 256 colunas e 64 termos por etapa. Mantém a ordem crescente de k. Testes cobrem coluna residual, transposição e tipos inteiro e float. |
| F55 | `--stats` no lote informa bytes úteis de imagem e resposta, MiB/s de ponta a ponta, janelas, PIDs, trabalhos e mapeamentos por slot. Um microteste separado mede cópias de 64 KiB a 4 MiB. Nenhum desses contadores mede diretamente o barramento físico. |
| F56 | Scanner incremental por linhas lógicas, com continuação, indentação, delimitadores, consultas e Unicode. O arquivo-fonte continua inteiro em uma String. |
| F57 | Cada entrada compactada usa três u32 para índice, linha e coluna. Identificadores e pontuação compartilham uma tabela por página. Há custos adicionais de tabela e expansão temporária no parser. |
| F58 | Expressões e páginas têm módulos próprios. Sem a palavra import, uma única passagem emite as páginas. Quando o texto contém import, a CLI primeiro identifica dependências e valida a sintaxe. A troca é optativa pelo argumento `--stream` e automática para fontes em lote. |
| F59 | Arena contígua reutilizável de comandos de topo. O empréstimo ao consumidor vale só para a visita. Nós internos ainda usam Box e são descartados após a visita. |
| F60 | Arquivos independentes em lote compilam simultaneamente. Em `--stream`, dependências podem ser lidas e analisadas em paralelo. O registro de símbolos e a emissão das dependências de um programa seguem ordem determinística. |
| F61 | O padrão considera paralelismo disponível e quantidade de entradas. Cada janela considera ainda até 16 MiB de tamanhos de arquivo estimados. Uma entrada maior avança sozinha. O lote evita abrir outro pool de análise de imports por tarefa. |
| F62 | Comparação de bytecode, erros, ordem, isolamento, microtestes de cópia e compilação. Validação multiplataforma em CI. |

Os filhos usam 50 milhões de passos, 100 mil objetos vivos, 16 MiB de arrays e profundidade de chamadas 128 por tarefa. O orçamento de passos desativa a especialização rápida. Não há repasse de flags de arquivos, banco, rede ou GUI. Os limites não são um teto de RSS do sistema, uma sandbox ou uma garantia de tempo para a compilação. Execute apenas programas confiáveis. Para interromper uma execução normal use os controles do terminal. Uma falha em um trabalho não desfaz a saída de janelas concluídas.

Os limites de 256 comandos ou 4.096 tokens sinalizam a próxima fronteira de topo elegível. Blocos, decoradores e cláusulas associadas permanecem juntos. Uma função grande pode ampliar a página. A fonte e os módulos importados continuam vivos durante a compilação incremental. A API de visita pode entregar páginas anteriores a um erro tardio. A CLI só executa após concluir a compilação. O modo original permanece o padrão para a execução individual.

## Validação reproduzível

```sh
cargo test --locked -p astra --test batch --test stream_compile
cargo test --locked --release -p astra --test base_performance -- --nocapture
cargo test --locked --release -p astra --test native_process_lab -- --nocapture
python3 tools/release_check.py
```

O teste de compilação compara o bytecode de 4.096 comandos em modo convencional, com uma passagem incremental e com descoberta seguida de emissão, sem I/O ou imports. O pico de tokens por página não mede RSS. O teste de cópia informa a mediana de cinco séries de 8 MiB úteis em cada tamanho de bloco. Não use tempos absolutos da CI como requisito de aprovação. Compare na mesma máquina, diferenciando cache frio e aquecido. O teste de processos do PR #30 mede filhos de uso único e não substitui uma medição do pool de `batch`.
