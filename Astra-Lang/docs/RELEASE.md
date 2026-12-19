# Astra 0.6.0 em desenvolvimento

Os pacotes desta versão são experimentais. Extraia o ZIP antes de executar. A pasta inclui o programa, exemplos, documentação, a extensão em código-fonte e as licenças das dependências. BUILD.txt informa a plataforma e o compilador. SHA256SUMS registra o conteúdo do pacote.

| Plataforma | Como iniciar no terminal | O que foi verificado |
| --- | --- | --- |
| Linux x86_64 com glibc | `./astra run examples/hello.astra` | Compilação e execução nativas |
| Windows x64 | `.\\astra.exe run examples/hello.astra` | Compilação cruzada e formato PE32+ |
| macOS Apple Silicon | `./astra run examples/hello.astra` | Compilação cruzada e formato Mach-O arm64 |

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
