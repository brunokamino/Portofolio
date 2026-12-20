# Manual independente da Astra

O manual reúne os capítulos de `Astra-Lang/docs` em um HTML que funciona offline. A busca filtra capítulos e seções. Use Ctrl+F para localizar um trecho específico. Os links para exemplos no GitHub dependem de conexão.

Na pasta `Astra-Manual`, use Python 3.10 ou posterior e Pandoc 3 para gerar `Astra-Manual-PT-BR.html` com `python3 build.py`. Para testar a página com Chrome e Playwright, execute `python3 verify.py`. O fluxo **Manual Astra** também gera o arquivo como artefato de cada revisão.

## Regra de revisão

Todo PR da Astra deve atualizar os capítulos afetados, incluindo parâmetros, exemplos, comportamento anterior e novos limites quando aplicável. Para mudanças internas, documente o impacto na execução ou na manutenção. O fluxo Manual Astra compara o PR com a base, exige mudança de conteúdo em pelo menos um capítulo listado em `build.py`, gera o HTML e testa a navegação no Chrome. A revisão humana deve conferir se todas as alterações foram cobertas.

O fluxo Astra ZIP só é acionado manualmente em `main` para atualizações críticas, com confirmação e justificativa. A geração do manual independe da publicação de instaladores.
