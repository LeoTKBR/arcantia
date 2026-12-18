# HLMP — Hogwarts Legacy Multiplayer

Servidor dedicado, launcher e mod em **Rust** para jogar Hogwarts Legacy num **mundo público** compartilhado.

> Projeto de fã, sem afiliação com Warner Bros. Games, Avalanche Software ou Wizarding World. Requer uma cópia
> legítima do jogo, aberta sempre pela loja (Steam/Epic). Nenhum arquivo do jogo é distribuído aqui.

```
 Jogador                                        Dono do servidor
┌────────────────────────────────┐            ┌──────────────────────────────┐
│ hlmp-launcher                  │ TCP 7777   │ hlmp-host (painel) ou        │
│   contas · personagem ─────────┼───────────►│ hlmp-server (console)        │
│   abre o jogo + injeta         │            │   portal de contas           │
│ HogwartsLegacy.exe             │ QUIC/UDP   │   mundo único (até 1000+)    │
│   └─ hlmp_mod.dll  ◄───────────┼───────────►│   MySQL gerenciado · UPnP    │
└────────────────────────────────┘ 7777       └──────────────────────────────┘
```

O **servidor é a fonte de verdade**: contas, personagem (casa, corpo, visual), posição, XP e regras de
combate ficam no banco dele. O jogo só executa o que o servidor manda.

## Estado

| Peça | Situação |
|---|---|
| Servidor | ✅ portal de contas, mundo público com área de interesse, PvP (3 modos), vida/dano/feitiços autoritativos, reaparecimento, criaturas com IA, NPCs com loja, saque/ouro/inventário, hora do dia e clima, XP e níveis, rates (experiência, saque, spawn), chat global gravado, mods em JavaScript, saves, MySQL gerenciado, abertura automática de portas; Windows e Linux |
| Painel do servidor (`hlmp-host`) | ✅ iniciar/parar, endereço, jogadores (lista para 1000+ com busca), expulsar/banir, avisos, convites de uso único, chat, mods, métricas, configurações, registro |
| Launcher | ✅ cadastro/login, criação de personagem, regras do servidor, detecção Steam/Epic, abrir + injetar, status do mod |
| Mod: rede, sincronização, HUD (lógica), reconexão | ✅ testado ponta a ponta **sem o jogo** (jogadores, feitiços, criaturas) |
| Mod: engine (entrada direta no mundo, criador, visual, bonecos, criaturas, feitiços, HUD, hora/clima) | ✅ provado no jogo real (conteúdo 1613387); o que falta conferir está em [mod-runtime.md](docs/mod-runtime.md#o-que-já-foi-provado-no-jogo) |

Detalhes em [docs/roadmap.md](docs/roadmap.md).

## Para jogadores

1. Baixe `hlmp-launcher-<versão>-windows.zip` e extraia (launcher e `hlmp_mod.dll` na mesma pasta).
2. Abra `hlmp-launcher.exe` e adicione o endereço que o dono do servidor passou.
3. Crie sua conta, escolha casa e corpo e clique em **JOGAR**. Na primeira entrada, o criador de personagem
   do jogo abre para você definir o visual, que fica salvo no servidor.

## Hospedando um servidor

1. Baixe `hlmp-server-<versão>-windows.zip` (ou gere com `build.bat`) e extraia numa pasta própria.
2. Abra **`hlmp-host.exe`** → **Iniciar servidor**. O MySQL, o certificado e a chave de dados são criados
   sozinhos em `data\`.
3. Ajuste `server.toml` (ou a aba **Configurações**): nome, vagas, cadastro (aberto, código fixo ou só com
   convite), **modo de combate** (`no_pvp`, `pvp`, `pvp_enforced`), **rates** de experiência, saque e spawn, chat, vida e reaparecimento, saves (autosave
   padrão de 1 h), área de visão, hora do dia e clima.
4. Porta: **7777, TCP e UDP**. O servidor tenta abri-la no roteador (UPnP, NAT-PMP, PCP); se não der, o
   painel mostra o passo a passo, inclusive para CGNAT. Para o Firewall do Windows, rode
   `liberar-firewall.bat` uma vez.
5. Compartilhe o endereço mostrado no painel. Faça **backup da pasta `data\`**.

Monstros, NPCs, lojas, itens, feitiços e spawns personalizados: [config/content/README.md](config/content/README.md).
Mods (comandos e regras próprias em JavaScript): [docs/mods.md](docs/mods.md).
Moderação (banir, avisos, convites) e métricas: [docs/painel.md](docs/painel.md).

**Linux** (servidor de console, sem painel): `build.sh` gera `hlmp-server-<versão>-linux-x86_64.tar.gz`;
veja `packaging/server-linux/LEIA-ME.txt`.

## Desenvolvimento

```bash
cargo test --workspace                                          # tudo verde?
cargo run -p hlmp-host -- --config config/server.example.toml   # painel do servidor
cargo run -p hlmp-bot -- --fingerprint <fingerprint> --count 2  # jogadores de teste
cargo build-client                                              # DLL + launcher (release)
target/release/hlmp-launcher.exe
```

Pacotes de distribuição em `builds\` (launcher e servidor separados, com MySQL e configuração):

```bat
build.bat            :: release + builds\launcher, builds\server, builds\*.zip
build.bat --check    :: roda antes fmt, sdk-check, clippy e testes
```

```bash
sh ./build.sh        # Linux: builds/server-linux + tarball do servidor
```

Passo a passo completo: [docs/development.md](docs/development.md).

## Estrutura

```
crates/
  hlmp-protocol/   mensagens, codec, validação, regras (puro)
  hlmp-net/        QUIC + TLS (fingerprint, troca de chaves pós-quântica), portal de contas
  hlmp-server/     servidor: net/ world/ mods/ db/ security/ content/ + Host
  hlmp-host/       painel gráfico do servidor
  hlmp-ui/         tema, artes e widgets compartilhados
  hlmp-sdk/        tipagens do jogo (núcleo UE + gerado do dump)
  hlmp-mod/        DLL injetada: handoff/ runtime/ sync/ game/ ue/
  hlmp-launcher/   interface do jogador: ui/ platform/
tools/
  sdk-gen/         gerador de tipagens + inspect/find no dump
  hlmp-bot/        jogadores simulados
  assets/          geração de artes (Pixellab)
  secrets/         wrappers que carregam chaves de keys/ sem expô-las
assets/            artes aprovadas (ui/*.png, icons/*.ico)
config/            server.example.toml + content/ (criaturas, NPCs, itens, feitiços, spawns) + mods/ (exemplos)
packaging/         LEIA-ME e scripts dos pacotes
sdk/               dump do jogo (headers) + bindings.toml
docs/              arquitetura, protocolo, runtime do mod, SDK, roadmap, ADRs
```

## Documentação

- [Arquitetura](docs/architecture.md) · [Protocolo](docs/protocol.md) · [Runtime do mod](docs/mod-runtime.md)
- [SDK e gerador](docs/sdk.md) · [Desenvolvimento](docs/development.md) · [Roadmap](docs/roadmap.md)
- [Painel do servidor](docs/painel.md) · [Mods do servidor](docs/mods.md)
- [Decisões (ADRs)](docs/adr/) · [Migrações do banco](crates/hlmp-server/migrations/README.md)
- Regras para agentes de IA: [CLAUDE.md](CLAUDE.md)

## Licença e termos

O HLMP **não é o jogo** nem o cliente do jogo: é um mod com ferramentas para criar e gerenciar servidores
multiplayer, e só funciona com uma cópia legítima do Hogwarts Legacy que você já tem. É **gratuito** e de
**código aberto**: qualquer pessoa pode baixar, usar, fazer fork, modificar e construir em cima do projeto. Não
tem afiliação com a Warner Bros. Games, a Avalanche Software, a Wizarding World nem as lojas.

- [Termos de uso](TERMOS-DE-USO.md) · [Aviso legal](AVISO-LEGAL.md)
- Licença dupla, à sua escolha: [MIT](LICENSE-MIT) ou [Apache 2.0](LICENSE-APACHE). Contribuições entram sob as
  mesmas duas licenças.
