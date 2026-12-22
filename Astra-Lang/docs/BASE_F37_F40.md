# Base F37–F40 · Núcleo da Astra

Registro de 21/12/2026 às 21h57 de Brasília. Referência inicial em `3d91976` (PR #28).

Esta sequência de manutenção preserva as fases de produto no [roadmap](ROADMAP.md). Excel, AstraNum 2.0, concorrência e AstraWeb mantêm seus marcos originais.

## F37 · Comparações

A ordenação e os extremos usam `operations::ComparisonDomain`. Cada coluna de ordenação e cada agregado de cada grupo têm estado próprio. O estado registra a presença de float e Decimal durante a passagem já existente. Assim um inteiro intermediário não mascara a incompatibilidade. Nenhuma conversão para float é forçada.

| Valores de um grupo | Resultado |
|---|---|
| 1, Decimal("2"), 3.0 | ValueError em min e max |
| 1, Decimal("2"), None | mínimo 1 e máximo Decimal("2") |
| None, None | mínimo e máximo None |

## F38 · Exceções

`errors.rs` separa a mensagem do tipo de falha. Aritmética e leitura por índice produzem `Fault` na origem. O despacho traduz erros de bibliotecas conforme a operação, as permissões e a causa registrada no orçamento. Uma mensagem de usuário nunca decide se a exceção é capturável. O decodificador JSON distingue sintaxe de limite e preserva a interface pública de `loads`.

Os adaptadores que retornam String continuam disponíveis. A API externa `RuntimeError` conserva localização e mensagem. A classificação tipada é interna à VM. A representação pública e os códigos de exceção do bytecode permanecem compatíveis.

## F39 · Recursos

`limits.rs` reúne os limites principais e o orçamento de trabalho por VM. A cobrança exata do último passo é válida. Uma tentativa acima do saldo registra uma falha fatal. A VM distingue memória de arrays, permissões, passos e tamanho de entrada. Limites de entrada impedem a recuperação automática de leituras parciais e preservam o tratamento explícito permitido pela API.

- Consultas usam até 100 mil linhas, 256 projeções e um milhão de células de saída.
- Join e ordenação usam até oito chaves e 8 MiB por orçamento de chaves.
- SQLite mantém 10 mil linhas por lote ou resultado, 100 mil células e 8 MiB de parâmetros. O callback continua amostrado a cada mil instruções, com janela de dez segundos.
- Os limites específicos de cada codec e os limites configuráveis do host continuam locais. O orçamento representa trabalho estimado e não mede o RSS total.

## F40 · Organização

O laço continua responsável pela pilha, pelos frames e pelo avanço da instrução. `dispatch.rs` retém os argumentos durante chamadas nativas e permite uma única repetição após GC em caso de falta de memória de arrays. `errors.rs` concentra captura, restauração de frames e rastreamento. Os módulos permanecem dentro de `astra-vm` para preservar as fronteiras públicas e o acesso ao heap. A biblioteca ORM compartilha a montagem de lotes entre inserção, atualização e upsert.

## Como validar

Na raiz de Astra-Lang, execute `python3 tools/release_check.py`. Os testes em `crates/cli/tests/f36_data.rs` passam pelo ciclo ASTC com especialização ligada e desligada e GC frequente. Eles cobrem as seis permutações para cada extremo, nulos, independência entre grupos e nomes de campos contendo mensagens reservadas. O teste unitário em `limits.rs` verifica saldo exato, excesso e execução ilimitada.

O objetivo desta alteração é consistência funcional. Qualquer afirmação de ganho de desempenho depende de medições separadas.
