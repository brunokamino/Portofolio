# AstraNum · F28

AstraNum é o módulo numérico nativo da Astra 0.12 em desenvolvimento. A própria VM fornece as 15 funções. Basta usar o executável desta revisão. NumPy e Python são usados na validação independente.

## Primeiro cálculo

~~~astra
import astranum as an

precos = an.array([[2.50, 4.00], [3.00, 6.00]])
quantidades = an.array([[10], [5]])
totais = an.matmul(precos, quantidades)
print(totais)
print(an.sum(totais))
~~~

A primeira loja totaliza 45, a segunda 60 e a soma é 105. Os valores usam ponto flutuante binário. Para valores monetários exatos, prefira inteiros em centavos e observe o limite de i64.

O [exemplo completo](../examples/astranum28.astra) pode ser executado com o comando abaixo.

~~~sh
astra run examples/astranum28.astra --stats --max-array-bytes 67108864
~~~

## Referência das funções

| Chamada | Comportamento |
|---|---|
| an.array(lista) | Copia um vetor ou uma lista retangular de linhas. Para um array existente, preserva a mesma referência imutável. |
| an.zeros(m, n) | Cria uma matriz float64 de zeros, inclusive com eixos vazios. |
| an.shape(a) | Devolve uma nova lista com as dimensões. Um vetor tem apenas uma dimensão. |
| an.dtype(a) | Retorna a string int64 ou float64. |
| an.nbytes(a) | Retorna o tamanho lógico dos dados em bytes. Uma vista e sua origem compartilham esses bytes. |
| an.transpose(a) | Inverte os eixos de uma matriz sem copiar os dados. Um vetor conserva sua forma. |
| an.get(a, i) | Lê a posição de um vetor. Para matrizes use an.get(a, linha, coluna). Índices negativos contam do fim. |
| an.tolist(a) | Materializa uma cópia independente em listas, limitada a 100.000 elementos numéricos. |
| an.sum(a) | Soma todos os elementos em ordem de linhas. |
| an.dot(a, b) | Produto interno de vetores de igual comprimento. Aceita também listas numéricas e evita materializar produtos. |
| an.matmul(a, b) | Multiplica matrizes m×k e k×n. O terceiro argumento opcional é um inteiro de 1 a 8. O padrão é 1. |
| an.add(a, b) | Soma elemento a elemento. Equivale ao operador .+ com arrays. |
| an.subtract(a, b) | Subtração elemento a elemento, também disponível com .- |
| an.multiply(a, b) | Produto elemento a elemento, também disponível com .* |
| an.divide(a, b) | Divisão elemento a elemento em float64, também disponível com ./ |

Os argumentos são posicionais. len(a) fornece o tamanho do primeiro eixo. Para ler elementos use an.get. Para comparar conteúdo use an.tolist em matrizes pequenas. A igualdade direta entre arrays compara os identificadores das vistas.

## Dimensões e tipos

Um vetor é alinhado ao último eixo. Eixos de mesmo tamanho são compatíveis e uma dimensão de tamanho 1 se expande pela outra. Ao menos um dos argumentos das operações elemento a elemento precisa ser um array. Um escalar numérico é válido na outra posição.

~~~astra
import astranum as an
coluna = an.array([[10], [20]])
linha = an.array([1, 2, 3])
print(coluna .+ linha)
print(an.multiply(linha, 2))
~~~

~~~text
[[11, 12, 13], [21, 22, 23]]
[2, 4, 6]
~~~

Uma lista vazia gera vetor int64 de comprimento zero. A presença de float na entrada promove o array inteiro para float64. Inteiros grandes podem perder precisão na promoção. Aritmética inteira sinaliza estouro no produto ou na soma. Divisão por zero, resultados não finitos, matrizes irregulares e tipos incompatíveis produzem diagnóstico. O módulo não implementa o conjunto completo de tipos e regras do NumPy.

## Execução e memória

- A VM guarda um identificador e a orientação da vista. O coletor rastreia o mesmo objeto para todas as vistas. O armazenamento é um Vec de i64 ou f64 por array criado, em ordem de linhas.
- Cada eixo admite até 100.000 itens. A VM verifica dimensões e multiplicações de tamanhos antes da reserva. O limite padrão dos buffers é 64 MiB. O limite pode ser ajustado em bytes com --max-array-bytes. Se faltar espaço, a VM coleta objetos inacessíveis e tenta novamente uma vez.
- Os contadores array_bytes e peak_array_bytes medem os buffers numéricos ainda alocados e o máximo simultâneo. Listas, pilhas das threads, metadados e demais partes do processo ficam fora dessa conta. Em parallel for as VMs filhas dividem o orçamento disponível. As estatísticas da VM principal não somam os picos das VMs filhas.
- O orçamento --max-steps debita trabalho nativo antes de multiplicar, incluindo duas operações por termo e a saída. O contador instructions indica instruções da VM.
- A multiplicação percorre blocos de 16 linhas e 64 termos. Em float64 com linhas contíguas à direita, o compilador pode emitir instruções SIMD. A matriz transposta à direita usa o percurso por passos. Cada thread escreve em linhas próprias e mantém a ordem da soma. Evite criar várias threads para matrizes pequenas.
- A API cria uma saída nova para cada operação. Buffers de saída reutilizáveis, tensores de ordem superior, indexação por fatia, BLAS, números complexos e mutação de vistas ficam para versões futuras.

## Compatibilidade e código

O formato permanece ASTC 7. Programas que importam astranum exigem uma VM com o novo módulo. O nome astranum passa a ser reservado para importação nativa. Os operadores vetoriais entre listas continuam seguindo as regras anteriores.

[Implementação dos arrays](../crates/vm/src/heap/astranum.rs) · [Multiplicação em Rust](../crates/vm/src/heap/astranum/kernel.rs) · [Testes](../crates/cli/tests/f28.rs) · [Desempenho e revisão](../validation/f28/REVISAO.md)
