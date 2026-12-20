# Astra Language

[Baixar Astra](#baixar-astra) · [Documentação](#documentação-da-astra) · [Código-fonte](Astra-Lang/)

## Baixar Astra

**Astra 0.12.0-dev** · Prévia experimental com as melhorias do [PR #20](https://github.com/brunokamino/Portofolio/pull/20)

Astra é uma linguagem para automação e análise de dados com sintaxe inspirada em Python. O compilador e a máquina virtual são escritos em Rust. Você pode executar arquivos `.astra` sem instalar o Python.

**[Baixar Astra Language para Windows x64 (.zip)](https://github.com/brunokamino/Portofolio/releases/download/astra-0.12.0-dev-pr20/Astra-Language-0.12.0-dev-win32-x86_64.zip)**

Para começar, escolha **Language**. O pacote inclui o console, o manual, exemplos e os arquivos da extensão para VS Code.

| Sistema | Language · completa | Runtime · essencial | Python · portátil |
| --- | --- | --- | --- |
| **Windows x64** | [Language ZIP](https://github.com/brunokamino/Portofolio/releases/download/astra-0.12.0-dev-pr20/Astra-Language-0.12.0-dev-win32-x86_64.zip) | [Runtime ZIP](https://github.com/brunokamino/Portofolio/releases/download/astra-0.12.0-dev-pr20/Astra-Runtime-0.12.0-dev-win32-x86_64.zip) | [Python ZIP](https://github.com/brunokamino/Portofolio/releases/download/astra-0.12.0-dev-pr20/Astra-Python-0.12.0-dev-win32-x86_64.zip) |
| **Linux x64** | [Language ZIP](https://github.com/brunokamino/Portofolio/releases/download/astra-0.12.0-dev-pr20/Astra-Language-0.12.0-dev-linux-x86_64.zip) | [Runtime ZIP](https://github.com/brunokamino/Portofolio/releases/download/astra-0.12.0-dev-pr20/Astra-Runtime-0.12.0-dev-linux-x86_64.zip) | [Python ZIP](https://github.com/brunokamino/Portofolio/releases/download/astra-0.12.0-dev-pr20/Astra-Python-0.12.0-dev-linux-x86_64.zip) |
| **macOS Apple Silicon** | [Language ZIP](https://github.com/brunokamino/Portofolio/releases/download/astra-0.12.0-dev-pr20/Astra-Language-0.12.0-dev-darwin-arm64.zip) | [Runtime ZIP](https://github.com/brunokamino/Portofolio/releases/download/astra-0.12.0-dev-pr20/Astra-Runtime-0.12.0-dev-darwin-arm64.zip) | [Python ZIP](https://github.com/brunokamino/Portofolio/releases/download/astra-0.12.0-dev-pr20/Astra-Python-0.12.0-dev-darwin-arm64.zip) |

Use **Runtime** para executar scripts com o mesmo motor da edição completa. Escolha **Python** para chamar a Astra a partir de um programa Python.

[Ver a versão publicada](https://github.com/brunokamino/Portofolio/releases/tag/astra-0.12.0-dev-pr20) · [Baixar SHA256SUMS](https://github.com/brunokamino/Portofolio/releases/download/astra-0.12.0-dev-pr20/SHA256SUMS) · [Todas as versões](https://github.com/brunokamino/Portofolio/releases)

### Primeira execução

**Já usa a prévia anterior?** As duas compilações têm o mesmo número de versão. [Instale a nova em outra pasta](Astra-Lang/docs/INSTALACAO.md#instalar-ao-lado-da-prévia-anterior) e preserve seus projetos.

1. Extraia o ZIP inteiro em uma pasta nova.
2. Para Language ou Runtime, abra o `.exe` no Windows ou execute o `.run` no Linux e no macOS. O pacote Python funciona na pasta extraída.
3. Na pasta instalada ou portátil, rode o exemplo dos pagamentos. O resultado esperado é `250.0`.

| Ambiente | Comando |
| --- | --- |
| Windows · PowerShell | `.\astra.exe run examples/total.astra` |
| Linux ou macOS · Terminal | `./astra run examples/total.astra` |
| Pacote Python | `python astra_runtime.py examples/total.astra` |

Os instaladores são experimentais e não têm assinatura de distribuidor. Consulte o [guia de instalação, verificação e atualização](Astra-Lang/docs/INSTALACAO.md).

### Experimente as novidades do PR #20

A edição Language inclui os [exemplos de métodos e janelas](Astra-Lang/docs/METODOS_E_JANELAS.md). No PowerShell, dentro da pasta instalada, use estes comandos.

```powershell
.\astra.exe run examples/metodos.astra
.\astra.exe run examples/dialogos/decisao.astra --gui
```

O primeiro exemplo imprime `55`. O segundo abre uma janela com as ações **Aprovar** e **Revisar** e requer Tcl/Tk 8.6 ou superior. No Linux ou macOS, use `./astra` no lugar de `.\astra.exe`.

## Documentação da Astra

| Assunto | Onde encontrar |
| --- | --- |
| Linguagem | [Visão geral](Astra-Lang/) · [Manual em português](Astra-Lang/docs/GUIA_PT_BR.md) · [Exemplos](Astra-Lang/examples/) |
| Arquitetura | [Evolução do lexer, parser e máquina virtual](Astra-Lang/docs/ARCHITECTURE.md) · [Código Rust](Astra-Lang/crates/) |
| Dados | [Objetos e SQLite](Astra-Lang/docs/OBJETOS32.md) · [Matrizes com AstraNum](Astra-Lang/docs/ASTRANUM.md) |
| Desempenho | [Astra e CPython](Astra-Lang/docs/BENCHMARKS.md) · [AstraNum e NumPy](Astra-Lang/validation/f28/REVISAO.md) |
| Desenvolvimento | [Histórico](Astra-Lang/CHANGELOG.md) · [Roadmap](Astra-Lang/docs/ROADMAP.md) · [Como gerar os ZIPs](Astra-Lang/docs/RELEASE.md) |
