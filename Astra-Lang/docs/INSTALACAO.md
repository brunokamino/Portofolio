# Astra 0.12.0-dev · Instalação e uso com Python

Abra a [prévia com somas em lote](https://github.com/brunokamino/Portofolio/releases/tag/astra-0.12.0-dev-batches). Escolha o ZIP pelo nome da edição e pelo sufixo do sistema.

| Sistema | Sufixo do ZIP |
| --- | --- |
| Windows x64 | `win32-x86_64.zip` |
| Linux x64 | `linux-x86_64.zip` |
| macOS Apple Silicon | `darwin-arm64.zip` |

Confira o SHA-256 do arquivo em `SHA256SUMS` e extraia o ZIP em uma pasta nova. Os pacotes são experimentais.

Escolha uma das duas edições instaláveis. As duas incluem a mesma VM Rust, compilador, console interativo, bibliotecas e integração opcional com Python. Nenhuma requer Python para executar código Astra diretamente.

- **Language** inclui o manual em português, exemplos extras e o código da extensão para VS Code. A instalação da extensão é opcional e manual.
- **Runtime** inclui o motor, os lançadores, licenças e o exemplo comparativo. O compilador e o interpretador compartilham o executável.
- **Astra-Python** é portátil. Extraia todos os arquivos juntos se quiser chamar a VM pelo Python sem instalar as outras edições. Inclui os binários nativos dos sistemas selecionados na montagem.

## Windows x64

Extraia o ZIP da edição desejada e abra o instalador .exe. Confirme o destino. A pasta abre no Explorador ao concluir. Abra Astra.cmd para usar o console ou execute no PowerShell dentro da pasta instalada.

```powershell
.\astra.exe --version
.\astra.exe run examples\total.astra
.\astra.exe repl
```

O destino padrão fica em %LOCALAPPDATA%\Programs\Astra-Language-0.12.0-dev ou %LOCALAPPDATA%\Programs\Astra-Runtime-0.12.0-dev. A build é experimental e não tem assinatura de distribuidor.

## Linux x64 e macOS Apple Silicon

Extraia o ZIP e, na pasta do instalador, execute o arquivo .run da sua edição. Exemplo para Linux com o kit completo.

```sh
chmod +x Astra-Language-0.12.0-dev-linux-x86_64.run
./Astra-Language-0.12.0-dev-linux-x86_64.run
cd ~/.local/opt/Astra-Language-0.12.0-dev
./astra run examples/total.astra
./astra repl
```

Para macOS o sufixo é darwin-arm64.run. Para o interpretador troque Language por Runtime também no nome da pasta. A build para macOS não foi notarizada. No console digite :quit para sair.

## Instalar ao lado da prévia anterior

Se já instalou a 0.12.0-dev do PR #17 ou #20, use uma pasta nova. A opção `--upgrade` exige uma versão mais recente e o número desta prévia continua o mesmo. Para a edição Language no Windows, extraia o ZIP e abra o PowerShell na pasta do instalador.

```powershell
$dest = "$env:LOCALAPPDATA\Programs\Astra-Language-Lotes"
.\Astra-Language-0.12.0-dev-win32-x86_64.exe --dest $dest
.\Astra-Language-0.12.0-dev-win32-x86_64.exe --verify --dest $dest
Set-Location $dest
.\astra.exe run examples/metodos.astra
```

No Linux ou no macOS, use `--dest "$HOME/.local/opt/Astra-Language-Lotes"` ao executar o instalador da sua plataforma. Para Runtime, troque Language por Runtime no arquivo e no destino. Os exemplos completos acompanham a edição Language. Extraia o pacote portátil Python em uma pasta vazia.

## Destino e remoção

O instalador não altera o PATH, associações de arquivos ou registro do sistema. Cria uma pasta nova por usuário. Para escolher outra pasta, execute o instalador com `--dest "caminho novo"`. Para conferir os arquivos, execute o mesmo instalador com `--verify` e repita o destino se tiver escolhido um. Arquivos modificados são sinalizados. A instalação sem --upgrade recusa uma pasta existente. Guarde seus projetos em outra pasta. Para desinstalar, salve qualquer trabalho pessoal e remova apenas a pasta da edição instalada.

## Atualização e reversão

Feche os processos da Astra. Execute o instalador novo fora da pasta a atualizar. Use o mesmo alvo e edição da instalação existente e indique o caminho explicitamente. No exemplo abaixo, a pasta ativa já contém a versão 0.11.

```sh
setup=./Astra-Language-0.12.0-dev-linux-x86_64.run
dest="$HOME/.local/opt/Astra-Language-0.11.0-dev"
"$setup" --upgrade --dest "$dest"
"$setup" --verify --dest "$dest"
"$dest/astra" --version
```

No PowerShell, a mesma operação usa o executável da edição instalada.

```powershell
$dest = "$env:LOCALAPPDATA\Programs\Astra-Language-0.11.0-dev"
.\Astra-Language-0.12.0-dev-win32-x86_64.exe --upgrade --dest $dest
.\Astra-Language-0.12.0-dev-win32-x86_64.exe --verify --dest $dest
```

Para desfazer a troca, execute o mesmo instalador novo com `--rollback --dest` e o caminho anterior. A pasta ativa conserva o nome original. O executável informa a versão efetiva. Se o lançador Python estiver em outro diretório, aponte ASTRA_BIN para o executável ativo.

O instalador prepara e confere a nova edição antes de renomear a anterior. A pasta vizinha com sufixo `.Astra-Language-0.12.0-dev.backup` ou `.Astra-Runtime-0.12.0-dev.backup` guarda a instalação antiga inteira em `previous`. Arquivos pessoais permanecem nessa cópia. A reversão restaura a anterior e preserva a nova em `updated`. Não há mesclagem de arquivos. Uma pasta de recuperação já existente impede outra atualização. Para repetir o ciclo, guarde-a em outro caminho.

A troca envolve duas renomeações. Se a segunda falhar, o instalador tenta restaurar a pasta ativa. Em caso de interrupção externa entre as renomeações, confira a pasta de recuperação. Se o destino estiver ausente, restaure a pasta preservada para o caminho original antes de tentar novamente. Use diretórios locais sob seu controle e mantenha uma cópia de segurança dos projetos. Os testes de atualização cobriram a passagem de 0.11 para 0.12 no Linux.

## Python 3.9 ou mais recente

No diretório extraído ou instalado, execute `python demo.py`. No Windows também pode usar `py demo.py` e no Linux ou macOS `python3 demo.py`. Não há pacotes pip obrigatórios. Caso o extrator não preserve a permissão de execução no Unix, use chmod +x no arquivo astra da subpasta bin do seu sistema.

```python
from astra_runtime import run_code, run_file

print(run_code('print("Olá da Astra!")').stdout, end="")
print(run_file("examples/total.astra").stdout, end="")
```

O módulo chama a VM em um novo processo. Use `python astra_runtime.py` para o console ou `python astra_runtime.py examples/total.astra` para um arquivo. Para usar outro binário, defina ASTRA_BIN com o caminho absoluto. run_file aceita .astra e .astc. run_code usa uma pasta temporária. Para importar módulos locais use run_file. Os parâmetros extras posicionais chegam ao programa após --. A API captura stdout e stderr. Falhas geram subprocess.CalledProcessError. Por padrão, timeout vale 30 segundos. É possível passar max_steps e allow_io=True. Execute somente programas de confiança. O limite de tempo não isola o programa do sistema.

## Exemplo comparativo

Em uma carteira, substitua apenas pagamentos nulos por 100. Mantenha os zeros legítimos.

```astra
import math

pagamentos = [150, None, 0]
total = [x ?? 100 for x in pagamentos] |> math.fsum
print(total)
```

```python
pagamentos = [150, None, 0]
total = sum(100 if x is None else x for x in pagamentos)
print(total)
```

Astra imprime 250.0 e Python imprime 250. O operador ?? preserva zero. A expressão |> passa a lista como primeiro argumento. math.fsum usa soma compensada em ponto flutuante, enquanto sum mantém inteiros nesse exemplo. Para somar centavos sem arredondamento, acumule inteiros dentro do limite de 64 bits da Astra. Python aceita inteiros maiores. O exemplo compara sintaxe e tipos, sem medir velocidade.
