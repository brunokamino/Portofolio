# AstraOT — laboratório de servidor MMORPG

Protótipo independente, inspirado na arquitetura de servidores OpenTibia.
Referência fixada: [The Forgotten Server v1.4.2](https://github.com/otland/forgottenserver/tree/31d6e85de2a86fb3f0e36c63509fba75b855b8bd).
O submódulo irmão OTServer-Referencia conserva a licença e o histórico de origem.
Para baixar a referência completa após clonar Portofolio:

```sh
git submodule update --init OTServer-Referencia
```

O código de AstraOT foi escrito separadamente: não inclui mapas, sprites ou scripts do Tibia. Não é compatível com OTClient nem com o protocolo Tibia. Não é um servidor de produção.

## Executar o laboratório

Requer Astra 0.12-dev desta revisão e Python 3.10+ apenas para o transporte HTTP provisório.
Na raiz do repositório:

```sh
cargo build --manifest-path Astra-Lang/Cargo.toml --locked --release -p astra
python3 AstraOT/server.py --astra Astra-Lang/target/release/astra
```

No Windows, use python e astra.exe. Em outro terminal:

```sh
curl -X POST http://127.0.0.1:8080/command -H 'Content-Type: application/json' -d '{"action":"create","name":"Knight"}'
curl -X POST http://127.0.0.1:8080/command -H 'Content-Type: application/json' -d '{"action":"move","name":"Knight","dx":1,"dy":0}'
curl -X POST http://127.0.0.1:8080/command -H 'Content-Type: application/json' -d '{"action":"attack","name":"Knight"}'
```

Mais dois ataques derrotam o rato, concedendo 25 XP, nível 2 e 5 moedas. Use action=status para consultar. Cada personagem começa em (1,1), a parede fica em (2,2), e o monstro compartilhado em (3,1). O mapa tem 8x8. O SQLite persiste personagens, posição, XP e monstro; para reiniciar use outro diretório de dados com --data. Não apague seu banco sem backup.

## Arquitetura e limitações

- server.py: HTTP/JSON restrito a loopback, validação de entrada e chamada da VM; um único processo servidor por diretório de dados.
- main.astra: regras de criação, movimento cardinal, colisão com parede/monstro, combate, recompensa, transações e persistência.
- Uma nova VM por comando. Sem autenticação, sessões reais, respawn, ataque de monstro, colisão entre jogadores, inventário ou relógio de mundo. Não expor à rede. O nome não autentica ninguém. O endpoint health confirma apenas o transporte.
- O protocolo HTTP é de laboratório, não o protocolo binário do TFS. O objetivo é substituir o adaptador Python por sockets nativos no futuro.

## Testes

```sh
ASTRA_BIN="$PWD/Astra-Lang/target/release/astra" python3 -m unittest discover -s AstraOT/tests -v
```

A suíte exige o executável real; não simula o motor. O workflow AstraOT MVP compila a Astra e executa os testes. A publicação fica em PR de rascunho até validação.

## Próximas etapas

AOT-02: AstraNet TCP, buffers binários, timeouts, conexões e event loop; API nativa da VM.
AOT-03: processo persistente, comandos ordenados, sessões, autenticação e tick de mundo.
AOT-04: selecionar protocolo/cliente exatos, implementar framing, login e handshake com testes de interoperabilidade; nenhuma chave ou asset proprietário incorporado.
AOT-05: mapa próprio, OTBM conforme especificação pública, visão, pathfinding, monstros, inventário, NPCs e respawn.
AOT-06: driver de banco externo, testes de carga, segurança e recuperação de falhas.

Antes de reutilizar código do TFS, avaliar GPL e conservar atribuições/licença. Não há promessa de compatibilidade ou capacidade de jogadores neste estágio.
