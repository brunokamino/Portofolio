# Contexto de engenharia

O workflow Graphify usa Python 3.12, Graphify local e um índice de documentos Markdown e reStructuredText. Reutiliza documentos pelo identificador do conteúdo Git. Em PRs, valida alterações de código e de base e cancela execuções superadas. Não exige chave de IA. A branch padrão publica um cache para seu SHA. Os artefatos ficam disponíveis por sete dias.

## Busca local

Na raiz, use uma pasta de saída nova fora da árvore. Os comandos abaixo usam um ambiente virtual já ativado.

```sh
python -m pip install graphifyy==0.9.138
python -I .github/graphify_index.py /tmp/contexto-repo
python .github/context/router.py index /tmp/contexto-repo
python .github/context/test_pipeline.py /tmp/contexto-repo
python .github/context/router.py search /tmp/contexto-repo "nome_da_funcao" "impacto da alteração"
```

Também é possível extrair o artefato da execução correspondente ao checkout. Se os SHAs divergirem ou houver alterações rastreadas locais, a busca recorre à leitura lexical. Em PRs o SHA testado pode ser um merge temporário. A busca local mostra código. O modo de histórico seleciona notas. Confira os trechos nas fontes antes de editar. O índice suplementar de Astra e GDScript usa padrões textuais.

## Ajuste por projeto

Edite `settings.json`. O modo automático distingue símbolo, histórico, correção, impacto, arte e refatoração. Para forçar um modo, adicione por exemplo `--mode impact`. Orçamentos iniciais de 300, 500, 800, 1200, 2000 e 3000 por pergunta, respectivamente. Com tiktoken instalado e `--o200k`, contam tokens o200k_base. Sem a opção, contam bytes UTF-8 como limite conservador. Para buscas simples o segundo resultado precisa atingir 85% da pontuação do primeiro. Mapeie termos em português para fragmentos de identificadores em `aliases`, por exemplo `{"pedido":["order"]}`. Use termos minúsculos sem acentos. Os limites de notas do Gemini são em caracteres e independentes dos limites locais.

Use `RAG/Current.md` para decisões e retomada. Inclua links Markdown relativos para as fontes. A fila opcional em `RAG/Queue.csv` aceita até dez códigos Etapa únicos por padrão. Um CSV incompleto, repetido ou acima do orçamento interrompe a consulta. O conteúdo da fila deve ser adequado para compartilhamento com o provedor quando esse envio for solicitado.

## Gemini sob demanda

Depois da integração na branch padrão, abra Actions e escolha **Contexto sob demanda**. Somente o proprietário pode disparar o processamento da branch padrão. Sem marcar o envio, a execução valida localmente a pergunta, o tamanho e a disponibilidade de evidências. Consulte o artefato `gemini-usage.json`. Os campos sem medição são nulos.

Para solicitar uma resposta real, configure o secret de Actions `GEMINI_API_KEY` no repositório e confirme o modelo disponível em `settings.json`. Marcar `send_to_gemini` envia a pergunta, trechos de até três documentos e a fila integral ao provedor, com limite de 12000 bytes para instruções e contexto. A seleção usa o grafo e transmite apenas documentação e fila como fontes. Documentos podem conter exemplos de código ou informações sensíveis. Revise-os antes do envio. Considere visíveis as entradas e artefatos de Actions em repositórios públicos.

O limite de saída é 2200 tokens. Não há repetição automática de chamadas. O recibo registra contadores informados pelo provedor, inclusive em resposta incompleta quando disponíveis. O arquivo `handoff.json` vincula as evidências aos trechos originais e exige revisão humana. O workflow não escreve no repositório, não comenta e não faz merge.
