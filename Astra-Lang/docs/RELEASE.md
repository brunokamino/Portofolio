# Astra 0.12.0 em desenvolvimento

**19/12/2026 · F26–F27.** O compilador emite ASTC 7. A VM aceita imagens de 1 a 7 sujeitas à verificação. [Notas e limites](F26_F27.md).

**Histórico de 19/12/2026 · F21–F25.** O compilador emite ASTC 6 e a VM lê arquivos de 1 a 6. Use compilador e VM da mesma revisão para os novos recursos. A [revisão da candidata](../validation/f21-f25/REVISAO.md) documenta testes locais e pendências.

Os pacotes desta versão são experimentais. Extraia o ZIP antes de executar. A pasta inclui o programa, exemplos, documentação, a extensão em código-fonte e as licenças das dependências. BUILD.txt informa a plataforma e o compilador. SHA256SUMS registra o conteúdo do pacote.

| Plataforma | Como iniciar no terminal | O que foi verificado |
| --- | --- | --- |
| Linux x86_64 com glibc | `./astra run examples/hello.astra` | Compilação e execução nativas |
| Windows x64 | `.\\astra.exe run examples/hello.astra` | cargo check para Windows GNU |
| macOS Apple Silicon | `./astra run examples/hello.astra` | cargo check para Apple Darwin |

Os binários de Windows e macOS não foram executados nesses sistemas, assinados para distribuição ou notarizados. Os testes visuais de Tk e a integração com o editor real continuam pendentes. O programa pode ler módulos locais. Use apenas código de confiança. A opção `--allow-io` habilita leitura e gravação de arquivos com as permissões da conta. A opção `--gui` permite iniciar o processo tclsh com Tk 8.6 ou superior disponível.

## Construção e verificação por plataforma

Use o diretório Astra-Lang do repositório, Python 3.11 ou superior, Rust com documentação local, Cargo, rustfmt e Clippy. As dependências do Cargo estão fixadas em Cargo.lock. Execute em cada sistema nativo.

```bash
python tools/release_check.py
python tools/package_release.py
```

O segundo comando usa o binário de release presente no diretório de destino e os avisos de licença do Rust e do Cargo. Use a mesma instalação de Rust para compilar e empacotar. As entradas ZIP têm ordem, permissões e data fixas. Compare os hashes após duas execuções com os mesmos arquivos. Essa comparação verifica o empacotamento. A reprodução integral do binário entre computadores ainda precisa de validação independente.

Para um binário compilado com `cargo build --locked --release --target TRIPLE`, informe o mesmo destino em `python tools/package_release.py --target TRIPLE`. Ao usar Zig, inclua `--zig-root` com o diretório da distribuição para adicionar os avisos de licença.

A validação cruzada usou Rust 1.100.1 e Zig 0.13.0 no Linux. O alvo Apple usou as bibliotecas de sistema fornecidas pelo Zig. O linker informou ausência de xcrun e do SDK local da Apple. No alvo Windows GNU, a ligação usou MinGW, a biblioteca de sincronização do Windows e o runtime de unwind do Zig. Para evitar duas definições de ___chkstk_ms, o linker utilizou uma cópia temporária da biblioteca de suporte do Rust sem o objeto duplicado. A instalação de Rust permaneceu intacta. Esses passos de compilação cruzada não substituem a verificação nativa.

## Antes de uma versão estável

- Validar os pacotes, os eventos gráficos e o editor em cada plataforma.
- Conferir as medições em [PERFORMANCE.md](PERFORMANCE.md) e investigar a inicialização e o acesso a coleções.
- Obter CI sem falhas, revisão independente e reprodução dos binários.

## Instaladores por usuário da Astra 0.10

O [guia de instalação](INSTALACAO.md) descreve as duas edições e a distribuição Python portátil. Para montar os instaladores, gere primeiro os arquivos de release com tools/package_release.py para os alvos desejados. O exemplo abaixo compila e testa no Linux x64.

```sh
python tools/package_release.py --out target/dist
python installer/build.py --input target/dist --out target/setup --targets x86_64-unknown-linux-gnu
ASTRA_DIST=target/setup python installer/test_install.py -v
```

Sem --targets a montagem requer os três arquivos de release. Instale as bibliotecas Rust dos alvos. Para compilação cruzada forneça as variáveis CARGO_TARGET_*_LINKER correspondentes. Para Windows, use --zig com o caminho do Zig para gerar o recurso de manifesto. O instalador inclui os arquivos na compilação. Os testes usam diretórios temporários e verificam a execução, a recusa de sobrescrita e a detecção de arquivos modificados. Execute os testes em cada plataforma antes de promover uma versão estável.

Para incluir os testes de atualização, defina também `ASTRA_PREVIOUS_DIST` com o diretório dos instaladores Language e Runtime da versão 0.11 para o mesmo sistema. Sem esse diretório, dois testes ficam marcados como ignorados. Confira o [relatório atual](F17_F19.md).
