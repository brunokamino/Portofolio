# O que fica na memória durante um laço?

```python
total = 0
for i in range(10000000):
    total = total + (i % 97) * 3
print(total)
```

A cada volta, só precisamos do índice, do resto e da soma. Em um trecho compatível, a VM reconhece essa sequência no bytecode e guarda o plano do último laço, identificado pela função e pela posição da instrução. O plano contém operações e números. Ele não mantém objetos do programa vivos.

Em até 128 iterações consecutivas, a VM calcula o primeiro resto e avança uma unidade por vez até voltar a zero. O divisor e os fatores vêm do programa. A soma continua na ordem original. Antes do lote, a VM calcula os extremos do termo e limita o deslocamento máximo de qualquer soma parcial. Se não conseguir provar que tudo cabe em 64 bits, usa a rotina com verificações individuais, que para antes do item que falhou. Uma chamada seguida de aritmética inteira e atribuição global também pode gravar o resultado sem um valor temporário na pilha. A execução com limite de passos mantém o caminho comum.

## Onde economizamos memória

| Etapa | Mudança | Limite |
| --- | --- | --- |
| O1 · Medição | `tools/memory_bench.py` mede pico de RSS, CPU de usuário e sistema e tempo total por processo | Linux com GNU time |
| O2 · Lexer | Linhas ASCII usam os bytes da fonte diretamente | Em Unicode, o buffer de caracteres preserva as colunas |
| O3 e O7 · Parser | A CLI descarta tokens consumidos por metades e libera páginas de comandos durante a compilação | A página fecha após atingir 256 comandos no nível superior. Blocos e declarações agrupadas ficam juntos |
| O4 e O5 · VM | Plano de laço e cálculo incremental do resto | Índice não negativo, passo 1 e divisor positivo para a rotina de resto |
| O6 · AstraNum | Um buffer livre do mesmo tipo pode atender a tamanhos diferentes. Todos os valores são zerados antes do uso | Até 512 KiB e capacidade de até duas vezes o pedido |
| O8 · Coletor | Marca ao enfileirar e acompanha o crescimento de listas e arrays | O limiar adicional vai de 4 a 32 MiB. A contagem de objetos continua ativa |
| O9 e O10 · Funções | 32 registradores inteiros reutilizados por execução. O plano é gerado na primeira chamada elegível após o aquecimento | De 2 a 8 argumentos, até 32 instruções e no máximo 32 posições entre argumentos e resultados |
| O11 · Laboratório JIT | Cranelift compila o laço de redução e a função na mesma unidade | Executável separado, até 4 argumentos, soma, subtração e multiplicação inteiras |
| O12 · Vetores | Laços contíguos para soma, subtração e multiplicação de array de ponto flutuante por escalar de ponto flutuante à direita | A geração de SIMD depende do compilador e do processador |

A paginação mantém a API `parse` e os nós internos existentes. `parse_pages` e `compile_pages` se aplicam ao arquivo de entrada da CLI. Módulos importados continuam em árvores completas. A análise léxica ainda produz todos os tokens antes da análise sintática.

O coletor continua sendo de marcação e varredura. Com mais de 4.096 posições e menos de um quarto delas ocupado, remove apenas o espaço livre no fim da arena, preservando os identificadores vivos. O cálculo em bytes cobre os buffers de listas e arrays. Strings, dicionários e outros objetos não entram nessa estimativa. O limiar é um gatilho de coleta, não um teto para o processo.

## Comparação com Rust nativo

[Execução e logs](https://github.com/brunokamino/Portofolio/actions/runs/50674635325) · [CI da revisão](https://github.com/brunokamino/Portofolio/actions/runs/50674635291) · [Amostras](memoria.json)

A base é o commit `8f50e38` da main. A revisão medida foi `05cd369`. O mesmo runner Linux executou os três programas em ordem alternada. Processador AMD EPYC 9V45 96-Core Processor, rustc 1.100.1 (20ddd0171 2026-11-25). Medianas do processo completo em milissegundos, incluindo a leitura e a compilação do programa Astra. Rust já compilado com `-O -C overflow-checks=yes`. Uma rodada de aquecimento, 7 medições por caso e três no teste de 100 milhões. Cada saída é conferida com Python ou, para os vetores, com o total esperado.

A variação compara o tempo da revisão com a base. Um percentual negativo indica menos tempo. A última coluna divide o tempo da revisão pelo do Rust. Na soma de vetores, M conta elementos, processados em blocos de mil.

| Operação | Volume | Base | Revisão | Rust | Variação | Revisão / Rust |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Aritmética | 1 M | 5,84 | 2,50 | 1,51 | -57,31% | 1,65× |
| Acumulador local | 1 M | 6,62 | 2,61 | 1,52 | -60,49% | 1,71× |
| Coleções | 1 M | 46,16 | 45,99 | 1,84 | -0,38% | 24,93× |
| Função unária | 1 M | 26,71 | 22,90 | 1,04 | -14,25% | 21,98× |
| Método | 1 M | 44,29 | 42,46 | 1,13 | -4,13% | 37,46× |
| Três argumentos | 1 M | 53,03 | 49,14 | 1,02 | -7,33% | 48,27× |
| Soma de vetores | 1 M | 2,43 | 2,43 | 0,80 | -0,22% | 3,02× |
| Aritmética | 10 M | 44,73 | 11,43 | 7,23 | -74,44% | 1,58× |
| Acumulador local | 10 M | 51,23 | 12,40 | 7,11 | -75,80% | 1,74× |
| Coleções | 10 M | 430,61 | 428,89 | 9,04 | -0,40% | 47,43× |
| Função unária | 10 M | 251,36 | 210,76 | 3,40 | -16,15% | 62,02× |
| Método | 10 M | 438,82 | 415,04 | 5,82 | -5,42% | 71,32× |
| Três argumentos | 10 M | 511,08 | 489,09 | 3,37 | -4,30% | 145,20× |
| Soma de vetores | 10 M | 7,81 | 7,93 | 2,21 | 1,56% | 3,59× |
| Aritmética | 100 M | 419,28 | 99,14 | 63,20 | -76,35% | 1,57× |
| Acumulador local | 100 M | 496,91 | 110,22 | 65,56 | -77,82% | 1,68× |

## Pico de memória residente

| Cenário | Base (MiB) | Revisão (MiB) | Variação |
| --- | ---: | ---: | ---: |
| ascii-1MiB | 9,11 | 4,96 | -45,52% |
| ascii-10MiB | 54,00 | 13,93 | -74,21% |
| ascii-100MiB | 504,08 | 103,92 | -79,38% |
| parser | 22,80 | 17,54 | -23,11% |
| arrays | 69,05 | 9,96 | -85,58% |

Os testes ASCII usam uma única linha de comentário e um comando de saída. Isolam o custo de copiar uma linha longa. O parser recebe 20 mil atribuições com operações aritméticas. O teste de arrays cria mil matrizes temporárias de 1 × 60 mil elementos. Cada cenário roda cinco vezes por versão com ordem alternada. No JSON, cada amostra de memória contém RSS em KiB, CPU de usuário, CPU de sistema e tempo total em segundos. A resolução do GNU time é limitada em processos curtos.

## Diário de 20/12/2026 · horário de Brasília

- 17h09 · A compilação apontou incompatibilidade na inicialização de 40 registradores. A revisão usa 32 e mantém execução comum para planos maiores.
- 17h11 · [Rodada inicial](https://github.com/brunokamino/Portofolio/actions/runs/50674158634). O custo de chamadas e métodos aumentou. O [laboratório JIT](https://github.com/brunokamino/Portofolio/actions/runs/50674158693) confirmou o resultado da redução e rejeitou estouros e operador sem suporte.
- 17h13 · [Segunda rodada](https://github.com/brunokamino/Portofolio/actions/runs/50674281615). Com paginação na CLI, os tempos de chamadas e métodos diferiram menos de 1% da base em 10 milhões de iterações. Passaram 705 testes em release.
- 17h16 · A validação dos limites por lote e a gravação direta de resultados passaram no Clippy e nos 705 testes em release. O teste do buffer confirmou a reutilização do mesmo endereço ao reduzir e ampliar a matriz e a limpeza dos dados anteriores.

Os dois laços de 100 milhões levaram 1,57 e 1,68 vez o tempo do Rust. Chamadas, métodos e coleções continuam muito mais caros. A soma de 10 milhões de elementos demorou 1,56% a mais que na base, uma diferença de 0,12 ms que pede repetição. Não há garantia de ganho em outros programas ou processadores. As rodadas anteriores usaram outro processador, por isso as comparações da tabela usam exclusivamente a mesma execução.

## Reprodução

No diretório `Astra-Lang`, com os dois executáveis de release disponíveis, rode os comandos abaixo. O fluxo manual [Astra native comparison](../../.github/workflows/astra-native.yml) também compila a base e o candidato. Para a tabela usamos sete rodadas nos dois tamanhos menores.

```bash
python3 tools/memory_bench.py target/baseline target/release/astra
python3 tools/native_bench.py target/baseline target/release/astra --runs 7
python3 tools/native_bench.py target/baseline target/release/astra --runs 3 --sizes 100000000 --arithmetic-only --output target/stress.json
cargo test --locked --workspace --release
```
