# Bruno Kamino Yamamoto · Portfólio

[Baixar Astra](#baixar-astra) · [Documentação](#documentação-da-astra) · [Outros projetos](#outros-projetos)

## Baixar Astra

**Astra 0.12.0-dev** · Prévia experimental

Astra é uma linguagem para automação e análise de dados com sintaxe inspirada em Python. O compilador e a máquina virtual são escritos em Rust. Você pode executar arquivos `.astra` sem instalar o Python.

**[Baixar Astra Language para Windows x64 (.zip)](https://github.com/brunokamino/Portofolio/releases/download/astra-dev-50556396925/Astra-Language-0.12.0-dev-win32-x86_64.zip)**

Para começar, escolha **Language**. O pacote inclui o console, o manual, exemplos e os arquivos da extensão para VS Code.

| Sistema | Language · completa | Runtime · essencial | Python · portátil |
| --- | --- | --- | --- |
| **Windows x64** | [Language ZIP](https://github.com/brunokamino/Portofolio/releases/download/astra-dev-50556396925/Astra-Language-0.12.0-dev-win32-x86_64.zip) | [Runtime ZIP](https://github.com/brunokamino/Portofolio/releases/download/astra-dev-50556396925/Astra-Runtime-0.12.0-dev-win32-x86_64.zip) | [Python ZIP](https://github.com/brunokamino/Portofolio/releases/download/astra-dev-50556396925/Astra-Python-0.12.0-dev-win32-x86_64.zip) |
| **Linux x64** | [Language ZIP](https://github.com/brunokamino/Portofolio/releases/download/astra-dev-50556396925/Astra-Language-0.12.0-dev-linux-x86_64.zip) | [Runtime ZIP](https://github.com/brunokamino/Portofolio/releases/download/astra-dev-50556396925/Astra-Runtime-0.12.0-dev-linux-x86_64.zip) | [Python ZIP](https://github.com/brunokamino/Portofolio/releases/download/astra-dev-50556396925/Astra-Python-0.12.0-dev-linux-x86_64.zip) |
| **macOS Apple Silicon** | [Language ZIP](https://github.com/brunokamino/Portofolio/releases/download/astra-dev-50556396925/Astra-Language-0.12.0-dev-darwin-arm64.zip) | [Runtime ZIP](https://github.com/brunokamino/Portofolio/releases/download/astra-dev-50556396925/Astra-Runtime-0.12.0-dev-darwin-arm64.zip) | [Python ZIP](https://github.com/brunokamino/Portofolio/releases/download/astra-dev-50556396925/Astra-Python-0.12.0-dev-darwin-arm64.zip) |

Use **Runtime** para executar scripts com o mesmo motor da edição completa. Escolha **Python** para chamar a Astra a partir de um programa Python.

[Ver a versão publicada](https://github.com/brunokamino/Portofolio/releases/tag/astra-dev-50556396925) · [Baixar SHA256SUMS](https://github.com/brunokamino/Portofolio/releases/download/astra-dev-50556396925/SHA256SUMS) · [Todas as versões](https://github.com/brunokamino/Portofolio/releases)

### Primeira execução

1. Extraia o ZIP inteiro em uma pasta nova.
2. Para Language ou Runtime, abra o `.exe` no Windows ou execute o `.run` no Linux e no macOS. O pacote Python funciona na pasta extraída.
3. Na pasta instalada ou portátil, rode o exemplo dos pagamentos. O resultado esperado é `250.0`.

| Ambiente | Comando |
| --- | --- |
| Windows · PowerShell | `.\astra.exe run examples/total.astra` |
| Linux ou macOS · Terminal | `./astra run examples/total.astra` |
| Pacote Python | `python astra_runtime.py examples/total.astra` |

Os instaladores são experimentais e não têm assinatura de distribuidor. Consulte o [guia de instalação, verificação e atualização](Astra-Lang/docs/INSTALACAO.md).

## Documentação da Astra

| Assunto | Onde encontrar |
| --- | --- |
| Linguagem | [Visão geral](Astra-Lang/) · [Manual em português](Astra-Lang/docs/GUIA_PT_BR.md) · [Exemplos](Astra-Lang/examples/) |
| Arquitetura | [Evolução do lexer, parser e máquina virtual](Astra-Lang/docs/ARCHITECTURE.md) · [Código Rust](Astra-Lang/crates/) |
| Dados | [Objetos e SQLite](Astra-Lang/docs/OBJETOS32.md) · [Matrizes com AstraNum](Astra-Lang/docs/ASTRANUM.md) |
| Desempenho | [Astra e CPython](Astra-Lang/docs/BENCHMARKS.md) · [AstraNum e NumPy](Astra-Lang/validation/f28/REVISAO.md) |
| Desenvolvimento | [Histórico](Astra-Lang/CHANGELOG.md) · [Roadmap](Astra-Lang/docs/ROADMAP.md) · [Como gerar os ZIPs](Astra-Lang/docs/RELEASE.md) |

## Outros projetos

- [Receitas de Vó](Receitas-de-Vo/) reúne receitas em um caderno digital responsivo que funciona sem cadastro.
- [Currículo interativo](index.html) apresenta o perfil profissional de Bruno Kamino Yamamoto na área de MIS e dados.
