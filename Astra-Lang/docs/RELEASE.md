# Astra 0.12.0-dev · Distribuição

O compilador gera ASTC 9 e a VM aceita imagens de 1 a 9. Consulte [objetos e compatibilidade](OBJETOS32.md) antes de migrar um programa. Para usar uma versão pronta, veja [instalação](INSTALACAO.md).

## Gerar os ZIPs no sistema de destino

Na raiz de `Astra-Lang`, use Python 3.11 ou superior, Rust estável com Cargo e a documentação do Rust. No Windows x64 use o toolchain MSVC e instale o Windows SDK com o compilador de recursos. No Linux use x86_64 GNU. No macOS use Apple Silicon com as ferramentas de linha de comando do Xcode.

```sh
rustup component add rust-docs
python installer/distribute.py
```

O script baixa as dependências fixadas em `Cargo.lock`, compila o motor em modo release e gera o pacote com licenças. O construtor verifica os hashes dos arquivos de entrada e incorpora cada edição ao instalador. A suíte de instalação executa os programas em pastas temporárias, testa a recusa de sobrescrita, a detecção de alterações e a integração Python. Dois testes de migração exigem `ASTRA_PREVIOUS_DIST` com os instaladores anteriores.

Os três ZIPs de cada sistema ficam em `target/packages/`. Language e Runtime contêm o instalador e um guia. Python contém a VM do sistema e os scripts portáteis. A distribuição é experimental, sem assinatura ou notarização.

## Publicação e integridade

O [fluxo Astra ZIP](https://github.com/brunokamino/Portofolio/actions/workflows/astra-zip.yml) separa os artefatos por sistema. Os PRs da Astra atualizam o manual. A distribuição de instaladores fica reservada a atualizações críticas. Para publicar, selecione a branch `main`, confirme a criticidade e informe a justificativa no fluxo manual. A execução cria uma tag própria. Confira os links públicos da nova prévia após a publicação. Os ZIPs usam a compilação padrão sem JIT. A publicação exige os nove arquivos das três plataformas e gera `SHA256SUMS`. Compare a linha do ZIP baixado com a saída de `Get-FileHash arquivo.zip -Algorithm SHA256` no PowerShell ou `shasum -a 256 arquivo.zip` no macOS e Linux.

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

## Montagem manual por alvo

O [guia de instalação](INSTALACAO.md) descreve as duas edições e a distribuição Python portátil. Para montar os instaladores, gere primeiro os arquivos de release com tools/package_release.py para os alvos desejados. O exemplo abaixo compila e testa no Linux x64.

```sh
python tools/package_release.py --out target/dist
python installer/build.py --input target/dist --out target/setup --targets x86_64-unknown-linux-gnu
ASTRA_DIST=target/setup python installer/test_install.py -v
```

Sem --targets a montagem requer os três arquivos de release. Instale as bibliotecas Rust dos alvos. Para compilação cruzada forneça as variáveis CARGO_TARGET_*_LINKER correspondentes. Para Windows GNU, use --zig com o caminho do Zig para gerar o recurso de manifesto. O instalador inclui os arquivos na compilação. Os testes usam diretórios temporários e verificam a execução, a recusa de sobrescrita e a detecção de arquivos modificados. Execute os testes em cada plataforma antes de promover uma versão estável.

Para incluir os testes de atualização, defina também `ASTRA_PREVIOUS_DIST` com o diretório dos instaladores Language e Runtime da versão 0.11 para o mesmo sistema. Sem esse diretório, dois testes ficam marcados como ignorados. Confira o [relatório atual](F17_F19.md).
