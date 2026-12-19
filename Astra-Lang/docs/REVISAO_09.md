# Revisão técnica da Astra 0.9.0-dev

## Decisão de desempenho

Na primeira implementação, o tempo mediano dos cinco testes de processamento subiu entre 16% e 34% frente à 0.8 (11 medições, before.json). A revisão manteve a VM de pilha e especializou trechos frequentes após o aquecimento. Abaixo estão as medianas finais em milissegundos por processo, incluindo inicialização. Menor é melhor.

| Caso | 0.8 | 0.9 genérica | 0.9 padrão | Variação vs. 0.8 | CPython 3.12.16 | Pico KiB 0.8 → 0.9 |
|---|---:|---:|---:|---:|---:|---:|
| Aritmética | 13,381 | 17,033 | 5,875 | −56,1% | 16,288 | 2932 → 3232 |
| Chamadas | 20,397 | 25,914 | 6,975 | −65,8% | 19,560 | 2916 → 3224 |
| Coleções | 25,542 | 30,037 | 13,297 | −47,9% | 23,088 | 2900 → 3192 |
| Dicionários | 20,242 | 24,522 | 4,843 | −76,1% | 15,730 | 2936 → 3228 |
| Objetos | 20,300 | 23,446 | 15,405 | −24,1% | 15,791 | 2932 → 3216 |
| Inicialização | 1,215 | 1,187 | 1,170 | −3,6% | 9,567 | 2924 → 3168 |

Linux x86-64, build release, 31 medições por variante em ordem alternada com conferência de saída. Nenhum caso padrão ultrapassou o limite de regressão de 5%. O pico residente foi medido separadamente em sete execuções por caso via VmHWM. Subiu de 244 a 308 KiB. O resultado de inicialização é pequeno e oscilou entre rodadas. Estes programas curtos não demonstram superioridade geral sobre Python.

## Revisão da VM e dos objetos

- F13.7–10. Blocos curtos de aritmética verificada usam um acumulador local. A especialização reduz despachos e valida a chave antes de reutilizar a posição no dicionário. O coletor reutiliza buffers de marcação. A comparação com a execução genérica mede o conjunto das otimizações. Não há medição isolada de cada mudança nem implementação completa de uma VM de registradores.
- A execução genérica ainda perde para a 0.8 nos cinco testes de processamento. Priorizar o custo do despacho genérico e investigar memória antes de ampliar os caches. Repetir as medições em máquinas nativas.
- A revisão de herança cobre inicialização, métodos sobrescritos, chamadas pelo ancestral léxico, métodos estáticos herdados e metadados inválidos. O bytecode novo exige leitor 3. A VM atual aceita imagens 1 e 2.
- Os testes em crates/cli/tests/language09.rs incluem falhas, coleta frequente, chaves em posições diferentes, tipos, permissões e equivalência de execução. A revisão foi local, sem aprovação independente.

## F14 e herança

Medianas de 11 execuções em ms, com aquecimento e conferência da saída. A medição inclui a criação dos dados.

| Operação | 0.9 padrão | Alternativa na 0.9 | 0.9 genérica |
|---|---:|---:|---:|
| Agrupar 20 mil registros | 11,970 | 19,308 em laço | 13,498 |
| Multiplicar 50 mil elementos | 6,582 | 8,772 com compreensão | 8,140 |
| 20 mil chamadas via super | 7,992 | 7,911 repetindo o mesmo código | 10,553 |
| Mil quadrados com impressão | 1,634 | 1,383 sequencial | 1,634 |

O agrupamento levou 38% menos tempo e a operação vetorial 25% menos. O laço paralelo levou 18% mais tempo nesta tarefa curta com saída ordenada. Prefira o sequencial para esse caso. A medição com super não isola o custo da herança.

## Reprodução e logs

A suíte Rust passou com 551 testes por configuração, em debug e release, com stable e 1.74.0. A verificação local inclui formatação, Clippy, 12 exemplos e três testes do medidor. Windows x64 e macOS ARM64 tiveram compilação cruzada. Falta executar os instaladores nesses sistemas. O ambiente Linux não tinha SDK local da Apple. Pacotes experimentais sem assinatura.

Use o executável release do commit a652d51 como referência em /tmp/base08. Na raiz da Astra-Lang execute os comandos abaixo.

```sh
python tools/release_check.py
cargo +1.74.0 test --workspace --locked
cargo +1.74.0 test --workspace --release --locked
python tools/benchmark.py --skip-build --baseline-exe /tmp/base08 --generic --runs 31 --json timing.json
python tools/memory.py /tmp/base08 > memory08.json
python tools/memory.py target/release/astra > memory09.json
python tools/measure_f14.py > workloads.json
target/release/astra run examples/relatorio09.astra --stats 2>vm.log
```

A pasta validation/0.9 no repositório contém as amostras, saídas esperadas, contadores e registros da validação. Consulte o [guia com exemplos](ASTRA_09.md) para os limites das funções.
