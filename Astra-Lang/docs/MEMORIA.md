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

[Execução e logs](https://github.com/brunokamino/Portofolio/actions/runs/50676096254) · [CI da revisão](https://github.com/brunokamino/Portofolio/actions/runs/50676096258) · [Amostras](memoria.json)

A base é o commit `8f50e38` da main. A revisão medida foi `294f065`. O mesmo runner Linux executou os três programas em ordem alternada. Processador AMD EPYC 7763 64-Core Processor, rustc 1.100.1 (20ddd0171 2026-11-25). Medianas do processo completo em milissegundos, incluindo a leitura e a compilação do programa Astra. Rust já compilado com `-O -C overflow-checks=yes`. Uma rodada de aquecimento, 7 medições por caso e três no teste de 100 milhões. Cada saída é conferida com Python ou, para os vetores, com o total esperado.

A variação compara o tempo da revisão com a base. Um percentual negativo indica menos tempo. A última coluna divide o tempo da revisão pelo do Rust. Na soma de vetores, M conta elementos, processados em blocos de mil.

| Operação | Volume | Base | Revisão | Rust | Variação | Revisão / Rust |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Aritmética | 1 M | 10,41 | 2,93 | 1,93 | -71,82% | 1,52× |
| Acumulador local | 1 M | 13,01 | 3,16 | 2,10 | -75,68% | 1,51× |
| Coleções | 1 M | 69,22 | 69,32 | 2,36 | 0,14% | 29,38× |
| Função unária | 1 M | 41,81 | 35,43 | 1,31 | -15,27% | 27,06× |
| Método | 1 M | 70,78 | 65,10 | 1,81 | -8,03% | 36,06× |
| Três argumentos | 1 M | 85,28 | 78,37 | 1,53 | -8,10% | 51,34× |
| Soma de vetores | 1 M | 3,37 | 3,16 | 1,05 | -6,10% | 3,00× |
| Aritmética | 10 M | 95,78 | 17,51 | 11,97 | -81,71% | 1,46× |
| Acumulador local | 10 M | 119,13 | 19,77 | 13,62 | -83,40% | 1,45× |
| Coleções | 10 M | 680,07 | 681,01 | 15,70 | 0,14% | 43,36× |
| Função unária | 10 M | 407,10 | 341,50 | 5,57 | -16,12% | 61,31× |
| Método | 10 M | 696,42 | 635,81 | 10,27 | -8,70% | 61,89× |
| Três argumentos | 10 M | 841,27 | 771,65 | 7,16 | -8,27% | 107,73× |
| Soma de vetores | 10 M | 12,68 | 10,68 | 3,15 | -15,81% | 3,39× |
| Aritmética | 100 M | 957,36 | 164,32 | 111,84 | -82,84% | 1,47× |
| Acumulador local | 100 M | 1201,53 | 188,00 | 128,47 | -84,35% | 1,46× |

## Pico de memória residente

| Cenário | Base (MiB) | Revisão (MiB) | Variação |
| --- | ---: | ---: | ---: |
| ascii-1MiB | 9,05 | 5,01 | -44,69% |
| ascii-10MiB | 54,04 | 13,95 | -74,19% |
| ascii-100MiB | 504,05 | 103,91 | -79,39% |
| parser | 22,77 | 17,51 | -23,10% |
| arrays | 69,13 | 9,95 | -85,61% |

Os testes ASCII usam uma única linha de comentário e um comando de saída. Isolam o custo de copiar uma linha longa. O parser recebe 20 mil atribuições com operações aritméticas. O teste de arrays cria mil matrizes temporárias de 1 × 60 mil elementos. Cada cenário roda cinco vezes por versão com ordem alternada. No JSON, cada amostra de memória contém RSS em KiB, CPU de usuário, CPU de sistema e tempo total em segundos. A resolução do GNU time é limitada em processos curtos.

## Diário de 20/12/2026 · horário de Brasília

- 17h09 · A compilação apontou incompatibilidade na inicialização de 40 registradores. A revisão usa 32 e mantém execução comum para planos maiores.
- 17h11 · [Rodada inicial](https://github.com/brunokamino/Portofolio/actions/runs/50674158634). O custo de chamadas e métodos aumentou. O [laboratório JIT](https://github.com/brunokamino/Portofolio/actions/runs/50674158693) confirmou o resultado da redução e rejeitou estouros e operador sem suporte.
- 17h13 · [Segunda rodada](https://github.com/brunokamino/Portofolio/actions/runs/50674281615). Com paginação na CLI, os tempos de chamadas e métodos diferiram menos de 1% da base em 10 milhões de iterações. Passaram 705 testes em release.
- 17h16 · A validação dos limites por lote e a gravação direta de resultados passaram nos 705 testes da revisão intermediária. O teste do buffer confirma a reutilização do endereço ao reduzir e ampliar a matriz.
- 17h20 · O [teste de métodos](https://github.com/brunokamino/Portofolio/actions/runs/50675067100) registrou aumento de 3,2% a 4,9% na leitura de campos. A VM passou a verificar o método vinculado ao receptor local e calcular leituras inteiras simples sem materializar a chamada. Se o campo tiver outro tipo, se houver uma propriedade protegida ou se a operação falhar, a execução comum assume.
- 17h25 · Na [nova medição](https://github.com/brunokamino/Portofolio/actions/runs/50675577635), a leitura levou de 14,7% a 44,9% menos tempo. A soma de vetores de 10 milhões de elementos ficou 9,9% mais lenta. 
- 17h30 · A verificação de finitude passou a usar uma redução booleana que permite verificar vários valores por vez. Foram testados NaN e infinito em posições iniciais, intermediárias e na cauda.

## Leitura de métodos na mesma máquina da tabela

Vinte medições de 240 mil chamadas por cenário, com resultados conferidos. Os tempos abaixo são da base e da revisão, em milissegundos.

```text
uma classe: 31.771 ms -> 27.124 ms (-14.6%)
duas classes: 43.092 ms -> 27.158 ms (-37.0%)
três classes: 42.991 ms -> 27.139 ms (-36.9%)
quatro classes: 48.999 ms -> 27.300 ms (-44.3%)
```

## Próximo passo para aproximar a Astra do Rust

O laço numérico especializado evita o despacho repetido da VM. A função de três argumentos ainda executa uma chamada dinâmica a cada iteração. A prioridade é compilar o laço e incorporar a função pura em uma única unidade, com verificações de identidade e tipo na entrada e retorno ao bytecode no primeiro item não executado. A segunda frente é manter coleções numéricas em buffers contíguos tipados e eliminar resultados intermediários quando for possível provar que não há referências externas ao buffer.

Comparar os tempos de cada linha apenas com a base da mesma execução. As rodadas anteriores usaram outros processadores. O desempenho desses laços não representa todos os programas.

## Reprodução

No diretório `Astra-Lang`, com os dois executáveis de release disponíveis, rode os comandos abaixo. O fluxo manual [Astra native comparison](../../.github/workflows/astra-native.yml) também compila a base e o candidato.

```bash
python3 tools/measure_methods.py target/baseline target/release/astra
python3 tools/memory_bench.py target/baseline target/release/astra
python3 tools/native_bench.py target/baseline target/release/astra --runs 7
python3 tools/native_bench.py target/baseline target/release/astra --runs 3 --sizes 100000000 --arithmetic-only --output target/stress.json
cargo test --locked --workspace --release
```
