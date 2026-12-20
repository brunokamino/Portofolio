# Como a Astra escolhe o que compilar

[Início](../README.md) · [Comparação com Python e Rust](DESEMPENHO_JIT.md) · [Classes, SQLite e HTTP](APLICACOES.md)

## Um programa, dois caminhos

O [exemplo de redução](../examples/reducao_jit.astra) chama dez milhões de vezes uma função que multiplica e soma. O compilador produz bytecode. A VM começa a executá-lo, confere a função ligada ao nome e pode incorporar a expressão ao laço nativo. O programa continua imprimindo `150000055000000`.

```bash
cargo build --release --locked -p astra --features jit
target/release/astra run examples/reducao_jit.astra --jit --stats
target/release/astra run examples/reducao_jit.astra --stats
target/release/astra run examples/reducao_jit.astra --no-specialize --stats
```

O primeiro comando de execução ativa o Cranelift. O segundo mantém as especializações da VM. O terceiro serve de referência para depuração. Em uma compilação com a funcionalidade JIT, `jit_iterations` no fluxo de erro conta as iterações efetivamente concluídas pelo código nativo. A compilação padrão e os instaladores publicados não ativam o Cranelift.

```mermaid
flowchart TD
    A[Bytecode verificado] --> B[Execução na VM]
    B --> C{Laço frequente?}
    C -->|Não| B
    C -->|Sim| D{Redução já especializada?}
    D -->|Sim| E[Executar lote na VM]
    D -->|Não| F{JIT habilitado e função elegível?}
    F -->|Não| G[Outras operações da VM]
    F -->|Sim| H[Validar função e tipos]
    H --> I[Compilar ou reutilizar código]
    I --> J{Lote sem estouro?}
    J -->|Sim| K[Gravar índice e soma]
    J -->|Não| L[Retomar antes do lote]
    E --> B
    G --> B
    K --> B
    L --> B
```

A especialização começa após 64 instruções quando permitida. A primeira versão do JIT cobre reduções `t = t + f(i, ...)` em laços globais ou locais com `range` de passo 1. Exige ao menos 4.096 iterações restantes, função global pura, índice como primeiro argumento e demais argumentos inteiros literais. Somente soma, subtração e multiplicação inteiras entram no código gerado. O módulo Cranelift pertence a uma execução da VM.

O cache guarda até 32 combinações de função chamadora, posição e função chamada, inclusive tentativas sem sucesso. Cada lote processa até 65.536 itens. A VM só publica o índice e o total se o lote terminar sem estouro. Caso contrário, invalida a entrada e retoma o bytecode com os dados anteriores. O limite de passos e a execução observada desativam a especialização. Alterar a função ligada ao nome também muda a chave usada pelo cache.

## Revisão de F01 a F12

| Fase | O que entrou | Onde termina a otimização |
| --- | --- | --- |
| F01 | [Cranelift chamado pela VM](../crates/vm/src/jit.rs) | Compilação opcional e ativação explícita |
| F02 | Geração de código após aquecimento | Apenas laços elegíveis com trabalho restante suficiente |
| F03 | Corpo da função incorporado à redução | Sem chamadas arbitrárias, efeitos externos ou recursão |
| F04 | Inferência local pelo bytecode e pelos valores observados | Sem inferência global de todo o programa |
| F05 | Registradores separados para inteiros e operações de ponto flutuante | O caminho de ponto flutuante cobre expressões puras homogêneas e finitas, sem literais no corpo |
| F06 | [Bloco contíguo de inteiros](../crates/vm/src/quick/batches.rs) para atualizar uma lista e somar os valores | Até 64 posições e 256 iterações por lote. A lista pública permanece dinâmica |
| F07 | Campo inteiro mantido em registrador durante atualizações repetidas | Revalida classe, campo e método antes do lote |
| F08 | Eliminação da instância temporária em `Cell(i).x` | Construtor exato que só atribui o campo lido. Objetos que escapam ficam no heap |
| F09 | [AVX para vetores densos](../crates/vm/src/heap/astranum.rs) | x86-64 com suporte detectado, blocos de ao menos 256 elementos, cauda escalar |
| F10 | [Coletor geracional](../crates/vm/src/heap.rs) com barreira de escrita | Experimental, ativado com `--generational`. Mantém coleta completa para pressão de bytes e limites |
| F11 | [Compilação antecipada](../tools/astra_aot.py) de uma função inteira para um executável | Uma função pura, sem executar o corpo principal do módulo |
| F12 | Divisão de vetores densos em até quatro tarefas | A partir de 262.144 elementos e com mais de um processador disponível |

O coletor geracional promove sobreviventes e registra contêineres antigos modificados para preservar referências a objetos jovens. Depois da primeira coleta completa, permite até sete coletas menores consecutivas. Use `--generational --stats` e acompanhe `minor_collections`. O teste de memória padrão usa o coletor padrão. A soma vetorial do comparativo usa blocos de mil elementos, acima do limiar AVX e abaixo do limiar paralelo.

## Compilação antecipada de uma função

Salve em `mix.astra` apenas a função abaixo.

```astra
def mix(x, y, z):
    return x * y + z
```

```bash
python3 tools/astra_aot.py target/release/astra mix.astra target/mix
target/mix 11 4 2
```

O executável imprime `46`. A ferramenta usa Python e `rustc` durante a construção. O programa gerado recebe argumentos inteiros, verifica estouro e não requer a VM. O comando tradicional `astra build` continua gerando bytecode ASTC.

## Validações e limites

Os testes diferenciais conferem a saída, a contagem de instruções e os erros em lotes globais e locais, inclusive quando a função muda. Há casos de alias de listas, promoção de objetos e limpeza de buffers, assim como testes de NaN, infinito e caudas não múltiplas de quatro. Consulte os [testes do JIT](../crates/cli/tests/jit.rs) e as [comparações da VM](../crates/cli/tests/range_fast.rs).

A [validação do código padrão](https://github.com/brunokamino/Portofolio/actions/runs/50678763028) usa Linux, Windows e macOS. A [comparação com JIT](https://github.com/brunokamino/Portofolio/actions/runs/50678763001) usa Linux x86-64. Os resultados não certificam o JIT em outras arquiteturas.

## O que fazer depois

| Prioridade | Mudança proposta | Critério para aceitar |
| --- | --- | --- |
| 0 | Investigar a regressão de 3,3% na leitura de métodos com três classes | Separar custo da resolução por classe, barreira de escrita e variação do código gerado. Comparar compilações com e sem a funcionalidade JIT |
| 1 | Medir o custo de compilar e adaptar o limiar do JIT à função e ao número de chamadas | Comparar arranque e execução aquecida em ao menos dois processadores, com JIT ligado e desligado no mesmo binário |
| 2 | Estender o JIT para argumentos locais invariantes e operações de ponto flutuante | Mesmas saídas, sinais de zero, erros, locais e resultados parciais da VM em programas gerados |
| 3 | Ampliar a especialização de listas e métodos para padrões diferentes dos microtestes | Medir alterações de tipo, referências compartilhadas e hierarquias com várias classes |
| 4 | Calibrar o coletor geracional | Medir pico de RSS, pausas p95 e p99, retenção de objetos antigos e tempo de CPU em sessões longas |
| 5 | Calibrar vetores e paralelismo | Comparar 1, 2 e 4 trabalhadores em tamanhos próximos aos limiares e medir a largura de banda |
| 6 | Evoluir dados e rede | Paginação do SQLite, testes de integração ODBC em ambiente autorizado e limites configuráveis no cliente HTTP |

Uma regressão mediana acima de 3% é sinal para repetir o cenário em outra máquina. Essa é uma recomendação de revisão. O custo de compilação, a alocação de memória e a CPU também precisam ser medidos antes de ativar uma otimização experimental por padrão.
