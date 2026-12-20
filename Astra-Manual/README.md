# Manual independente da Astra

O manual reúne os capítulos de `Astra-Lang/docs` em um HTML que funciona offline. A busca filtra capítulos e seções. Use Ctrl+F para localizar um trecho específico. Os links para exemplos no GitHub dependem de conexão.

Na pasta `Astra-Manual`, use Python 3.10 ou posterior e Pandoc 3 para gerar `Astra-Manual-PT-BR.html` com `python3 build.py`. Para testar a página com Chrome e Playwright, execute `python3 verify.py`. O fluxo **Manual Astra** também gera o arquivo como artefato de cada revisão.
