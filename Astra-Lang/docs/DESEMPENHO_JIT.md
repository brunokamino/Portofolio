# Astra, CPython e Rust no mesmo computador

[Início](../README.md) · [Como funciona o JIT](PLANO_VM.md) · [Amostras em JSON](desempenho-jit.json) · [Execução completa](https://github.com/brunokamino/Portofolio/actions/runs/50678763001)

Quanto custa chamar uma função dez milhões de vezes? No exemplo abaixo, a Astra do PR #23 levou **781,69 ms**. A revisão F01–F12 levou **17,25 ms**, incluindo a compilação JIT. O contador da VM registrou 9.999.844 iterações nativas.

```python
def ajustar(x, peso, adicional):
    return x * peso + adicional

total = 0
for i in range(10000000):
    total = total + ajustar(i, 3, 7)
print(total)
```

O exemplo usa nomes em português e faz as mesmas operações do caso `multi` do [comparador](../tools/performance.py). O programa em [Rust](../benchmarks/native.rs) recebe o tamanho em tempo de execução, é compilado com otimização e mantém as verificações de estouro. Todos imprimem `150000055000000`.

![Fatores de aceleração em dez milhões de operações](ganhos-jit.svg)

## Resultados

Medianas em milissegundos. Em cada linha, o menor tempo é o mais rápido. **Ganho** divide o tempo do PR #23 pelo da revisão. Valores abaixo de 1 indicam perda. **Python/Astra** e **Astra/Rust** dividem os tempos na ordem indicada. M significa milhão.

### 10 milhões de operações

| Caso | PR #23 | Astra F01–F12 | CPython | Rust | Ganho | Python/Astra | Astra/Rust |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Aritmética | 14,552 | 7,801 | 1.095,925 | 10,990 | 1,87× | 140,48× | 0,71× |
| Acumulador local | 16,054 | 8,728 | 643,589 | 10,938 | 1,84× | 73,74× | 0,80× |
| Lista | 650,512 | 66,512 | 2.157,357 | 11,915 | 9,78× | 32,44× | 5,58× |
| Função unária | 354,355 | 17,510 | 1.658,198 | 5,997 | 20,24× | 94,70× | 2,92× |
| Método | 634,109 | 62,514 | 1.647,715 | 9,857 | 10,14× | 26,36× | 6,34× |
| Três argumentos | 781,689 | 17,253 | 1.681,945 | 7,664 | 45,31× | 97,49× | 2,25× |
| Soma vetorial | 11,286 | 8,551 | 487,006 | 2,490 | 1,32× | 56,96× | 3,43× |

### 100 milhões de operações

| Caso | PR #23 | Astra F01–F12 | CPython | Rust | Ganho | Python/Astra | Astra/Rust |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Aritmética | 132,610 | 66,522 | 11.767,720 | 101,028 | 1,99× | 176,90× | 0,66× |
| Acumulador local | 148,826 | 76,583 | 6.695,206 | 100,795 | 1,94× | 87,42× | 0,76× |
| Função unária | 3.525,051 | 154,420 | 16.548,396 | 50,427 | 22,83× | 107,17× | 3,06× |
| Três argumentos | 7.760,941 | 156,745 | 16.937,606 | 66,841 | 49,51× | 108,06× | 2,35× |

### 1 milhão de operações

| Caso | PR #23 | Astra F01–F12 | CPython | Rust | Ganho | Python/Astra | Astra/Rust |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Aritmética | 2,731 | 1,896 | 119,230 | 2,001 | 1,44× | 62,88× | 0,95× |
| Acumulador local | 2,778 | 2,057 | 72,532 | 1,913 | 1,35× | 35,26× | 1,08× |
| Lista | 66,699 | 8,162 | 227,396 | 2,096 | 8,17× | 27,86× | 3,89× |
| Função unária | 36,936 | 3,391 | 180,417 | 1,498 | 10,89× | 53,20× | 2,26× |
| Método | 64,764 | 7,590 | 176,289 | 1,910 | 8,53× | 23,23× | 3,97× |
| Três argumentos | 79,431 | 3,428 | 180,321 | 1,647 | 23,17× | 52,60× | 2,08× |
| Soma vetorial | 2,932 | 2,800 | 59,178 | 1,036 | 1,05× | 21,13× | 2,70× |

## De onde vêm os ganhos

- **Funções** · A VM incorpora o corpo de uma função pura ao laço. Com 10 milhões de chamadas, o ganho foi de 20,24× para um argumento e 45,31× para três.
- **Objetos** · O contador de instância atualiza o campo em lotes verificados. Ganho de 10,14×. O teste separado de leitura alterna de uma a quatro classes.
- **Listas** · Uma região de inteiros é copiada para um bloco contíguo na pilha e gravada de volta depois de conferir todo o lote. Ganho de 9,78×.
- **Aritmética** · A VM reconhece as reduções antes de consultar o JIT. No resto com divisor positivo, o lote pode ser dividido nos pontos em que o resto volta a zero.
- **Vetores** · Comparamos o mesmo número de somas em blocos de mil. Python usa listas e compreensão, Rust usa vetores e Astra usa AstraNum. O custo inclui os contêineres. Esses blocos podem usar AVX em x86-64 compatível. Não atingem o limiar do paralelismo.

### Por que o laço pode levar menos tempo que a referência Rust?

A expressão é a mesma nos fontes, mas a VM reconhece uma progressão com resto periódico. Ela calcula um resto inicial por lote e processa segmentos até o resto voltar a zero. O Rust de referência usa `i % 97` ou `i % 71` em cada iteração e deixa a otimização para o compilador. Uma implementação manual do mesmo algoritmo em Rust pode ter outro resultado. O teste não compara os limites de velocidade das linguagens.

## Pontos de atenção

Os 18 casos principais levaram menos tempo que no PR #23. Na bateria separada, as leituras de métodos levaram de 1,7% a 3,3% mais tempo. Essa perda já apareceu em outras rodadas e merece investigação antes de ativar novos caminhos por padrão. O pico de memória das matrizes temporárias subiu cerca de 1,4%.

Uma mediana isolada não demonstra ganho universal. A compilação tem custo inicial e os exemplos privilegiam laços regulares. Tipos mistos, operações de entrada e saída e chamadas com efeitos podem ter perfis diferentes. O código gerado pelo JIT é usado nos casos de função unária e três argumentos. Os demais ganhos vêm de especializações da VM.

## Memória e métodos em testes separados

Os dois relatórios abaixo usam a compilação candidata com Cranelift disponível, mas sem ativar o JIT ou a coleta geracional. Um percentual positivo indica aumento do consumo ou do tempo.

| Pico de RSS | PR #23 (MiB) | Candidata (MiB) | Variação |
| --- | ---: | ---: | ---: |
| ascii-1MiB | 5,15 | 5,21 | 1,06% |
| ascii-10MiB | 14,15 | 14,11 | -0,30% |
| ascii-100MiB | 104,09 | 104,11 | 0,02% |
| parser | 17,57 | 17,75 | 1,00% |
| arrays | 10,09 | 10,23 | 1,43% |

Cada cenário roda cinco vezes. Os três primeiros leem uma linha de comentário ASCII, o parser recebe 20 mil atribuições e o último programa aloca mil matrizes temporárias de 60 mil elementos. Os resultados mostram o pico do processo inteiro.

| Leitura de métodos | PR #23 (ms) | Candidata (ms) | Variação |
| --- | ---: | ---: | ---: |
| 1 classe | 25,02 | 25,54 | 2,06% |
| 2 classes | 25,03 | 25,45 | 1,68% |
| 3 classes | 24,77 | 25,58 | 3,28% |
| 4 classes | 24,71 | 25,33 | 2,52% |

São 240 mil chamadas por execução e 20 medições por cenário, alternando os receptores. A leitura de métodos é um teste diferente da atualização de um contador em laço.

## Histórico por revisão

| Revisão | Evidência da própria rodada |
| --- | --- |
| [0.12 e CPython](BENCHMARKS.md) | Em Linux, o CPython levou de 2,77 a 3,89 vezes o tempo da Astra nos cinco programas daquela bateria |
| [Primeiras reduções](RUST_NATIVE.md) | Em 10 milhões de iterações, aritmética de 388,39 para 97,13 ms e acumulador local de 517,17 para 120,71 ms |
| [PR #22](REGISTERS.md) | Registradores reduziram o tempo da função de três argumentos de 2.168,38 para 842,66 ms. A soma vetorial caiu de 270,19 para 13,14 ms |
| [PR #23](MEMORIA.md) | O pico de RSS caiu 79,39% na linha ASCII de 100 MiB, 23,10% nas 20 mil atribuições e 85,61% nas matrizes temporárias |
| [F01–F12](PLANO_VM.md) | JIT na VM, lotes de listas e objetos, coletor geracional opcional, AVX e compilação antecipada de funções puras |

Cada rodada histórica usa seu próprio par de executáveis. Processadores e entradas variaram. Não multiplique os ganhos entre linhas.

## Como reproduzir

- Base `549de00`, após o merge do PR #23. Revisão medida `4bd053c` com formatação aplicada antes de compilar. O comparador ativa `--jit` na candidata.
- INTEL(R) XEON(R) PLATINUM 8573C, Linux-7.0.0-1024-azure-x86_64-with-glibc2.43. CPython 3.15.3 e rustc 1.100.1 (20ddd0171 2026-11-25). A versão exata de cada ferramenta está no JSON.
- Cada amostra mede um processo completo, incluindo inicialização. Os executáveis Astra e Rust são compilados antes da medição. Astra e Python também carregam o programa fonte. A ordem dos quatro processos alterna a cada rodada.
- Um aquecimento e cinco, sete ou três amostras para 1, 10 ou 100 milhões, respectivamente. A maior entrada cobre os quatro casos escalares. O comparador encerra em caso de divergência de saída ou ausência de execução nativa nos dois casos esperados.
- O comparativo de memória usa a configuração padrão. O coletor geracional é opcional e exige uma medição dedicada para avaliar pausas e retenção.

Execute o fluxo manual [Astra native comparison](../../.github/workflows/astra-native.yml) ou, no diretório Astra-Lang com a base já compilada em `target/baseline`, execute os comandos abaixo.

```bash
cargo build --locked --release -p astra --features jit
python3 tools/performance.py target/baseline target/release/astra
python3 tools/memory_bench.py target/baseline target/release/astra
python3 tools/measure_methods.py target/baseline target/release/astra
```

## Diário de 20/12/2026 · horário de Brasília

- 17h39 · Merge do [PR #23](https://github.com/brunokamino/Portofolio/pull/23) na main e criação da branch de integração.
- 17h43 · Primeiro teste do JIT ligado à VM. Depois da correção de uma referência ao módulo de registradores, os testes de resultado, contagem de instruções e estouro passaram.
- 17h47 · [Primeira comparação com os quatro executáveis](https://github.com/brunokamino/Portofolio/actions/runs/50677967793). A função com três argumentos acelerou 39,80 vezes em 10 milhões de chamadas. A soma vetorial levou cerca de 9,8% mais tempo. As leituras de métodos também ficaram mais lentas.
- 17h49 · [Segunda comparação](https://github.com/brunokamino/Portofolio/actions/runs/50678112517). Com o laço aritmético verificado antes do JIT e os segmentos periódicos, o tempo para 100 milhões de iterações caiu de 165,06 para 66,85 ms naquela máquina. O JIT passou a cobrir acumuladores locais e a verificar mudanças de função.
- 17h55 · A revisão da tabela principal integrou a verificação de finitude à passagem AVX, reduziu o limiar vetorial e retirou a barreira de escrita de leituras puras. Os tempos das revisões intermediárias não substituem os dados dessa tabela.
- 18h05 · 713 testes em release com JIT passaram em Linux. As verificações da compilação padrão passaram em Linux, macOS e Windows. O ganho vetorial foi de 1,32× em 10 milhões de elementos. A leitura com três classes foi 3,3% mais lenta.
