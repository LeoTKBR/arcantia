# Arquitetura

## Princípio: o servidor é a fonte de verdade

O ARCANTIA é um **mundo público único** hospedado por um dono de servidor. Contas, personagens (casa, corpo,
visual), posição salva, progresso (XP/nível), regras de combate, conteúdo (criaturas, NPCs) e o **mapa do
servidor** (portas, baús, teleportes, viagem rápida, zonas) vivem **no servidor**, no MySQL e nos TOML do dono. O cliente (launcher + mod) apenas:

1. autentica o jogador e entrega a sessão ao jogo;
2. executa na engine o que o servidor manda (entrar no mundo, aplicar o personagem, mover os outros);
3. relata o que acontece localmente (posição, visual recém-criado) para o servidor **validar**.

Nada que o cliente diz sobre si é aceito sem validação: o servidor descobre a conta pelo token e revalida
estados, visuais e textos (`arcantia_protocol::validate`).

## Visão geral

```mermaid
flowchart LR
    subgraph PC do jogador
        L[arcantia-launcher<br/>egui] -- grava ticket --> T[(session.json)]
        L -- abre pela loja<br/>+ injeta DLL --> G
        subgraph G[HogwartsLegacy.exe]
            M[arcantia_mod.dll]
        end
        T -- lê e apaga --> M
        M -- mod-status.json --> L
    end
    subgraph Máquina do dono
        H[arcantia-host<br/>painel egui] --> S
        S[arcantia-server<br/>lib: Host] --> DB[(MySQL gerenciado<br/>data/mysql)]
        S --> C[(content/*.toml)]
        S --> MP[(mapa/*.toml)]
        H -- editor do mapa<br/>mundo.toml --> MP
    end
    L -- TCP 7777 ou 7778 + TLS<br/>portal de contas --> S
    M <-- QUIC/UDP 7777<br/>controle + datagramas --> S
    B[arcantia-bot] <-- QUIC --> S
```

1. **Launcher** → portal de contas (TCP): status e regras, cadastro, login, criação do personagem.
2. **Jogar**: o launcher abre o jogo **pela loja** (Steam/Epic), espera a janela, grava o
   `LaunchTicket` (token, nunca a senha) e injeta `arcantia_mod.dll`.
3. **Mod** → servidor (QUIC): `Hello` com o token → `Welcome` com o personagem do banco e as regras.
4. **Bootstrap** no jogo: sai do menu inicial direto para o mundo. Conta nova: abre o criador de
   personagem do jogo e envia o visual (`SubmitLook`). Conta existente: aplica o visual e a posição
   salvos.
5. **Sincronização** a 30 Hz: estado local por datagrama → snapshots dos jogadores próximos →
   interpolação → bonecos remotos.

## Crates

```mermaid
flowchart BT
    protocol[arcantia-protocol<br/>mensagens · codec · validação · regras]
    net[arcantia-net<br/>QUIC · TLS PQ · portal de contas]
    sdk[arcantia-sdk<br/>layouts UE + gerado]
    ui[arcantia-ui<br/>tema · artes · widgets]
    server[arcantia-server<br/>lib + bin console]
    host[arcantia-host<br/>painel do servidor]
    mod[arcantia-mod<br/>cdylib]
    launcher[arcantia-launcher]
    bot[arcantia-bot]
    gen[sdk-gen] -. gera .-> sdk
    net --> protocol
    server --> net
    host --> server
    host --> ui
    mod --> net
    mod --> sdk
    launcher --> net
    launcher --> ui
    bot --> net
```

| Crate | Responsabilidade | Não deve |
|---|---|---|
| `arcantia-protocol` | Tipos de mensagem, codec, validação, regras (`PvpMode`), portal de contas, ticket | fazer IO, depender de tokio/jogo |
| `arcantia-net` | QUIC, TLS (pinning + troca de chaves pós-quântica), stream de controle, cliente do portal | conhecer regras de jogo |
| `arcantia-server` | Portal de contas, sessões, mundo autoritativo, banco, conteúdo, abertura de portas, `Host` | depender de `arcantia-sdk` ou de UI |
| `arcantia-host` | Painel gráfico do dono: iniciar/parar, jogadores, configurações, registro | ter regras de servidor próprias (usa `arcantia_server::Host`) |
| `arcantia-ui` | Tema bruxo, artes do Pixellab embutidas, widgets | conhecer rede ou jogo |
| `arcantia-sdk` | Layouts de memória e nomes do jogo | acessar memória |
| `arcantia-mod` | Integração com o jogo, bootstrap, sincronização | colocar lógica de jogo em `ue/` |
| `arcantia-launcher` | UI do jogador, contas, ticket, iniciar pela loja, injeção | decidir algo que o servidor decide |

## Servidor (`crates/arcantia-server/src`)

```
host.rs        Host::start: conteúdo → TLS → chave mestra → banco → servidor → rede (usado pelo
               bin de console e pelo painel)
lib.rs         start(): sobe portal de contas, endpoint QUIC, mundo e tarefas de persistência
config.rs      server.toml: [gameplay] (PvP, nível, vida, reaparecimento, área de interesse),
               [rates] (exp, saque, spawn), [chat] (histórico, flood, retenção),
               [mods], [world] (relógio e clima), [persistence], [database]...
net/           accounts.rs (portal TCP) · session.rs (sessão QUIC)
               · reach/ (como chegar aqui: local.rs placa e VPNs, igd.rs UPnP, pmp.rs NAT-PMP/PCP,
               public.rs IP público e CGNAT, mod.rs tarefa, estado e passos para o dono)
world/         mod.rs (ator) · combat.rs (vida, dano, recargas, morte, proteção)
               · entities.rs (spawns e IA de criaturas/NPCs) · economy.rs (inventário, lojas, saque)
               · clock.rs (hora e clima) · interest.rs (grades espaciais) · rng.rs (SplitMix64)
               · persistence.rs (política de saves) · progression.rs (curva de
               níveis, XP por abate, rates) · chat.rs (histórico em memória e limite de envio)
               · mods.rs (eventos para os mods, pedidos deles, chat retido)
               · map/ (mapa no mundo: objects.rs ids estáveis, diferença e visibilidade · doors.rs
               · chests.rs · travel.rs teleportes, viagem rápida e janela de graça · zones.rs · area.rs)
mods/          manifest.rs (mod.toml, package.json, ordem) · permissions.rs · engine.rs (QuickJS por
               mod, limites) · manager.rs (thread dos mods) · storage.rs · js/ (api.js, compat.js)
db/            Store (MySQL | memória) · um arquivo por domínio · managed.rs (MySQL gerenciado)
security/      auth.rs (Argon2id, tokens, limite por IP) · crypto.rs (AES-256-GCM, chave mestra)
content/       model.rs (TOML: criaturas, NPCs, spawns, itens, feitiços) · validate.rs · carga
               recursiva de content/
map/           model.rs (TOML do mapa) · mod.rs (MapPack: camadas de mapa/, mundo.toml do editor,
               validate_map contra o conteúdo)
```

```mermaid
flowchart LR
    A[portal TCP<br/>net/accounts] --> DB[(Store)]
    I[Endpoint QUIC] -->|1 task por conexão| S1[net/session]
    S1 -- autentica token,<br/>carrega personagem --> DB
    S1 -- WorldCmd --> W[World<br/>ator único]
    W -- ServerMessage<br/>fila por jogador --> S1
    W -- Snapshot por<br/>área de interesse --> C[(conexões)]
    W -- PersistCmd --> P[persist_loop] --> DB
    W -- ChatRecord --> K[chat_loop<br/>em lotes] --> DB
    W -- ModEvent<br/>try_send --> MD[mods<br/>thread própria]
    MD -- WorldCmd::Mod --> W
    MD -- StorageCmd --> MS[mods::storage] --> DB
```

- **Mundo = ator.** O estado de jogo só muda dentro de `world/`, via `WorldCmd`. Sem `Mutex` em estado de
  jogo: funcionalidade nova vira comando novo.
- **IO de banco fora do ator.** A sessão autentica e carrega do banco antes de entrar no mundo. O mundo
  emite `PersistCmd` (saves, abates) para `persist_loop`, que grava sem travar o tick.
- **Saves:** ao entrar (primeira posição válida), ao sair, no autosave (padrão 1 h), ao desligar e pelo
  botão "Salvar agora". Tudo configurável em `[persistence]` e registrado em `save_log`.
- **Banco fora do ar:** falhas passageiras são repetidas (saves por alguns segundos, chat por alguns
  minutos); XP e inventário de quem ganhou ou gastou algo vão de novo em cada save. Quem sai e volta em
  até 2 minutos continua do estado em memória (`World::departed`): vida, recargas, derrota, XP e itens, sem
  depender de a gravação já ter terminado. Reconectar não devolve a vida nem desfaz uma derrota.
- **Chat global:** `World::chat` limita por conta, limpa o texto, manda a **todos** os jogadores e registra
  em dois lugares: o log do servidor (`data/logs`) e a tabela `chat_messages`, por uma fila própria que não
  atrasa os saves. As últimas mensagens ficam em memória (relidas do banco ao ligar) e vão a quem entra em
  `ChatHistory`. Opções em `[chat]`; consulta pela aba Chat do painel (`Host::chat_log`).
- **Mods:** scripts do dono, um runtime QuickJS por mod, todos numa thread própria. O mundo nunca espera por
  eles: manda eventos por um canal limitado e recebe pedidos como comandos. Só a mensagem de chat aguarda
  (até 0,5 s) se algum mod ouve o chat. Guia em [mods.md](mods.md); decisões no
  [ADR 0015](adr/0015-mods-do-servidor.md).
- **Mundo público:** até `max_players` (padrão 1000). A lista de jogadores é global; os snapshots usam
  a área de interesse (`view_distance`, `max_visible_players`).
- **Combate autoritativo:** o mod só **relata** (`CastSpell { spell, target }`). O mundo confere
  feitiço existente, vida, nível, recarga, alcance (a partir da última posição que o **servidor**
  conhece, com folga de rede) e `pvp_mode`, e decide dano/cura (`world/combat.rs`). Recusa vai como
  `SpellRejected` com o motivo em pt-BR. Eventos: `SpellCast`, `Damaged` e `VitalsChanged` vão para os
  envolvidos (conjurador, alvo, atacante, vítima) e para quem **vê o ator** pela área de interesse (o mesmo
  conjunto que recebe os estados dele: no máximo `max_visible_players` por jogador; de uma criatura, quem a
  conhece); `Died` e `Respawned` de jogador, raros e que mudam o estado dele, vão para todos a até
  `view_distance` (o `Respawned` também perto de onde ele caiu). Regra e números: `docs/desempenho.md`.
- **PvP:** `pvp_mode` = `no_pvp` | `pvp` | `pvp_enforced` (uma zona do mapa pode trocar o modo dentro dela;
  entre dois jogadores vale o mais restritivo dos dois lugares). Vida chegando a zero por feitiço de outro
  jogador chama `World::player_killed`, e o abate fica em `pvp_kills`. No Enforced, derrotar quem tem mais
  experiência rende a diferença entre os dois × `[rates] exp`, se a vítima estiver no máximo
  `pvp_max_level_diff` níveis acima (0 = sem limite).
- **Níveis e rates:** o banco guarda a experiência **total**; o nível é sempre derivado dela pela curva
  (`LevelCurve`: a barra do nível N vai de 0 a `level_xp_base × N²`) e recalculado ao entrar. `[rates]`
  multiplica experiência (criaturas e abates), saque (chance e ouro) e a velocidade com que criaturas
  renascem. Ver [ADR 0013](adr/0013-chat-e-rates.md).
- **Morte e reaparecimento:** derrotado, o jogador pede `Respawn` (atendido assim que passar
  `respawn_secs`), volta no `respawn` da zona do mapa onde caiu, no `[[player_spawn]]` padrão do mapa, em
  `respawn_point` ou onde caiu (nessa ordem) com vida cheia e fica
  `respawn_protection_secs` sem receber dano (atacar encerra a proteção). Fora de combate, regenera
  `player_regen_per_sec`. Vida máxima = `player_base_health + player_health_per_level × (nível − 1)`.
- **Criaturas e NPCs:** os spawns de `content/` viram entidades ao subir o mundo. A IA
  (`world/entities.rs`) roda a cada tick só onde há jogador por perto (grade espacial; paradas procuram
  alvo 4×/s): hostil persegue e ataca, neutra revida, amigável/NPC nunca ataca, `leash_radius` faz voltar e
  curar. O movimento é por *steering*: aceleração e giro limitados, frenagem na chegada, margem entre parar e
  voltar a andar e separação do bando (detalhes em [desempenho.md](desempenho.md)). Derrotada, rende
  `experience`, `gold` e `loot` ao autor do golpe final (gravados via `PersistCmd`).
- **Réplica:** cada jogador conhece um conjunto de entidades (`EntitiesSpawned`/`EntitiesDespawned` em
  lotes de 32, recalculado 4×/s, até `max_visible_entities` dentro de `view_distance`, no máximo 4
  lotes por vez e só com folga na fila de saída). Estados vão por datagrama `ServerDatagram::Entities`
  (32 por datagrama): os que mudaram a cada tick e cada um uma vez por segundo (escalonado pelo id), no
  máximo 4 datagramas por jogador por tick (os mais perto primeiro, o resto em rodízio). Jogadores parados
  também vão só 1×/s (`world/replication.rs`).
- **Lojas e inventário:** `Interact` devolve `Dialogue` (falas + ofertas com estoque); `BuyItem` confere
  distância, estoque, ouro e espaço (`world/economy.rs`). Inventário (ouro + itens) no banco
  (`character_wallet`, `character_items`); personagem novo recebe `starting_gold`.
- **Relógio e clima:** `[world]` define duração do dia, hora inicial e sorteio ponderado de clima.
  `WorldTime` vai no `Welcome`, a cada minuto e quando o clima muda; o cliente avança a hora sozinho.
- **Métricas (painel, só locais):** `ServerHandle::metrics` → `WorldMetrics` (tick médio/máximo,
  datagramas e mensagens desde a última consulta, desconexões por lentidão, entidades vivas/total,
  uptime). Toda mensagem de controle passa pela caixa de saída do ator (`World::flush`), que conta o
  envio e desconecta quem está com a fila cheia. No servidor de console, `--metrics-every <s>` registra as
  mesmas métricas no log (testes de carga: [desempenho.md](desempenho.md)).
- **Mapa do servidor** ([map.md](map.md)): a pasta `mapa/` (camadas à mão + `mundo.toml` do editor do painel) é
  validada ao iniciar e publicada sem reiniciar (`ServerHandle::apply_map`). O estado fica no ator
  (`world/map`): objetos com ids estáveis numa grade espacial, enviados por área de interesse em lotes
  (`MapObjectsSpawned`/`Despawned`) e republicados por diferença; portas e baús (estado em memória, saque pelo
  servidor); teleportes por área (~10 Hz) e viagem rápida (`TravelTo`), todos por `World::teleport`, que muda a
  posição no servidor e abre uma janela de graça para os datagramas antigos; pontos de viagem descobertos no banco
  (`character_waypoints`, via `PersistCmd`); zonas (~5 Hz) que trocam o modo de PvP e protegem de dano; spawns do
  mapa com ids próprios. Regras sobre o que é nativo do jogo (`NativeRules`) vão para o mod, que esconde ou deixa
  atravessável, nunca destrói.
- **Conteúdo:** criaturas, NPCs, spawns, itens e feitiços em TOML, validados ao iniciar (ver
  `config/content/README.md`). `crate::start(config, content, identity, store, keys)` recebe o pacote
  já validado.

## Mod (`crates/arcantia-mod/src`)

```mermaid
flowchart TB
    DllMain -->|thread| R[runtime::run]
    R --> TK[handoff::ticket]
    R --> N[runtime::net::NetClient<br/>thread tokio]
    R --> E[ue::Engine::init<br/>GObjects · FNamePool · ProcessEvent]
    E --> H[ue::hooks<br/>detour ProcessEvent → fila da game thread]
    R --> BS[runtime::bootstrap<br/>menu → mundo → personagem]
    R --> L[runtime::sync_loop]
    L <--> N
    L --> SY[sync::RemotePlayers<br/>interpolação]
    BS --> GB[game::GameBridge]
    L --> GB
    GB --> UB[game::ue_bridge<br/>reflexão + CallFrame]
    R --> ST[handoff::status → launcher]
```

- `GameBridge` isola o jogo: bootstrap e sincronização são testados com pontes falsas
  (`tests/sync_e2e.rs`).
- Escritas e chamadas de função vão para a **game thread** pela fila drenada no hook de `ProcessEvent`.
- Funções do jogo são localizadas **por nome** em tempo de execução; os parâmetros são montados por
  reflexão (`ue::call::CallFrame`).
- Detalhes de engine: [mod-runtime.md](mod-runtime.md). Regras: `crates/arcantia-mod/CLAUDE.md`.

## Segurança

| Ameaça | Defesa |
|---|---|
| Servidor falso / interceptação | TLS 1.3 com fingerprint fixado (TOFU no launcher, aviso se mudar) |
| "Colher agora, decifrar depois" | troca de chaves só `X25519MLKEM768` (pós-quântica híbrida) |
| Vazamento do banco | senhas Argon2id; tokens só como SHA-256; IPs cifrados com AES-256-GCM (`data/keys/master.key`) |
| Força bruta | limite por IP no portal; conta bloqueada após 5 senhas erradas |
| Cliente trapaceando | servidor revalida estado, visual e texto; XP e abates só pelo servidor |
| Mod com defeito ou abusivo | runtime isolado sem disco/rede/processos, limite de tempo e memória, permissões, suspensão por erros; não recebe IP, senha nem token |
| Segredos no repositório (público) | `keys/*.env` fora do git; hook bloqueia leitura pelo agente |

## Decisões registradas

- [ADR 0001 — Workspace Rust e fronteiras entre crates](adr/0001-workspace-rust.md)
- [ADR 0002 — Transporte QUIC com fixação de certificado](adr/0002-transporte-quic.md)
- [ADR 0003 — Injeção pelo launcher e ticket em arquivo](adr/0003-injecao-pelo-launcher.md)
- [ADR 0004 — SDK gerado por lista e funções por nome](adr/0004-sdk-gerado.md)
- [ADR 0005 — Servidor como fonte de verdade, contas e personagem no banco](adr/0005-servidor-fonte-de-verdade.md)
- [ADR 0006 — Portal de contas em TCP, jogo em UDP](adr/0006-portal-de-contas-tcp.md)
- [ADR 0007 — MySQL gerenciado pelo servidor](adr/0007-mysql-gerenciado.md)
- [ADR 0008 — Criptografia: troca de chaves pós-quântica e dados cifrados em repouso](adr/0008-criptografia.md)
- [ADR 0009 — Mundo público único com área de interesse e modos PvP](adr/0009-mundo-publico.md)
- [ADR 0010 — Saves e conteúdo configuráveis em TOML](adr/0010-saves-e-conteudo.md)
- [ADR 0011 — UPnP e endereço compartilhável](adr/0011-upnp.md) (substituído pelo 0014)
- [ADR 0012 — Assinatura pós-quântica](adr/0012-assinatura-pos-quantica.md)
- [ADR 0013 — Chat global gravado, curva de níveis, XP por diferença e rates](adr/0013-chat-e-rates.md)
- [ADR 0014 — Como os jogadores chegam no servidor](adr/0014-como-chegar-no-servidor.md)
- [ADR 0015 — Mods do servidor em JavaScript](adr/0015-mods-do-servidor.md)
