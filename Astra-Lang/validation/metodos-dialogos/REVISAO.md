# PR #20 · Métodos e diálogos

20/12/2026 · 09h30 de Brasília · Base [7ca4b70](https://github.com/brunokamino/Portofolio/commit/7ca4b704ca5832cf1d708918c553926875946af6)

## Primeira medição

O [ensaio inicial](https://github.com/brunokamino/Portofolio/actions/runs/50625151593/job/156211356256) compara o cache de uma classe da base com o de duas classes. Esta rodada antecede a unificação da leitura de atributos locais e globais. Cada processo faz 240 mil chamadas. A mediana inclui inicialização, compilação do fonte e execução. O teste alterna a ordem dos binários em 20 rodadas após o aquecimento e verifica o resultado a cada vez.

| Classes no mesmo ponto de chamada | Base | Primeiro ajuste | Variação do tempo |
| --- | ---: | ---: | ---: |
| Uma | 23,581 ms | 22,965 ms | −2,6% |
| Duas | 32,586 ms | 28,004 ms | −14,1% |
| Três | 32,112 ms | 32,119 ms | +0,02% |

A diferença com três classes é pequena demais para concluir que houve melhora ou piora. O teste unitário do cache isola outro indicador. Alternando duas classes em dez mil acessos, há duas buscas completas. Um terceiro identificador pode expulsar um dos dois anteriores. Cada entrada passou a reservar dois pares opcionais em vez de um. Sem classes, a VM não reserva o vetor.

## Segunda medição e ajuste final

A segunda alteração combina a leitura de variável local com a consulta do atributo no caminho especializado. A [segunda rodada](https://github.com/brunokamino/Portofolio/actions/runs/50625500039/job/156212406986) reduziu o tempo com duas classes em 15,2%, mas aumentou em 10,6% com três. A falha de cache fazia o despachante repetir a leitura da variável.

A terceira revisão preserva a variável na pilha e retoma na instrução de acesso ao atributo. Usa três pares de índices por entrada, com um índice de classe reservado para indicar uma posição livre. Acrescentamos o caso de quatro classes para medir o comportamento além dessa capacidade. Cada entrada usa seis palavras de máquina. Em 64 bits, a tabela tem no máximo 48 KiB de dados, contra 24 KiB na base.

Na [terceira rodada](https://github.com/brunokamino/Portofolio/actions/runs/50625921770/job/156213708449), a queda de 13,1% no tempo com três classes veio acompanhada de aumento de 6,4% com quatro. A substituição por ordem de chegada eliminava justamente a classe da chamada seguinte. A revisão final mantém as duas primeiras classes e substitui apenas a terceira associação, sem aumentar a tabela. Isso permite reaproveitar metade dos acessos após o aquecimento no padrão cíclico de quatro classes. Quando os tipos mais frequentes mudam, as duas posições fixas podem perder utilidade.

Para consultar a medição da revisão mais recente, abra [as verificações do PR](https://github.com/brunokamino/Portofolio/pull/20/checks) e selecione o trabalho `methods`. Cada execução compara a candidata com a base do PR. Os executores variam entre rodadas. Use os pares da mesma rodada ao interpretar as diferenças.

O [guia](../../docs/METODOS_E_JANELAS.md) contém os passos de reprodução. A integração gráfica usa janelas Tk reais em uma tela virtual Linux. A aparência, o foco e os atalhos em desktops físicos Windows e macOS precisam de validação manual. Os ZIPs anteriores não são modificados por esta revisão.
