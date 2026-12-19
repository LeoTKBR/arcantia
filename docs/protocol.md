# Protocolo de rede (versão 6)

Fonte da verdade: `crates/arcantia-protocol` (`PROTOCOL_VERSION = 6`). Este documento acompanha o código.

## Dois canais, dois transportes

| Canal | Transporte | Porta padrão | ALPN | Para quê |
|---|---|---|---|---|
| **Jogo** | QUIC sobre **UDP** | 7777 | `arcantia/1` | sessão de jogo: eventos (stream) e estado contínuo (datagramas) |
| **Portal de contas** | **TCP** + TLS 1.3 | 7777 e 7778 (jogo + 1) | `arcantia-accounts/1` | status, cadastro, login, criação de personagem |

O caminho rápido (posição a cada tick) é UDP. O TCP fica com o que não precisa de baixa latência: uma
requisição, uma resposta e a conexão fecha.

O portal atende em TCP na porta do jogo e em `accounts_port`, então basta abrir uma porta no roteador.

**Endereço** (`arcantia_protocol::ServerAddress`), o mesmo no launcher e em `public_address`:

| Formato | Jogo (UDP) | Contas (TCP) |
|---|---|---|
| `host[:porta]` | `porta` (padrão 7777) | a mesma porta; se não for o portal, a seguinte |
| `host[:porta]/9000` | `porta` | 9000 |
| `host[:porta]/outro:9000` | `porta` | `outro:9000` (túneis com um endereço por protocolo) |

IPv6 com porta usa colchetes: `[2001:db8::1]:7777`. Vale sempre a porta digitada: a `game_port` do status é a
interna do servidor e pode não ser a de fora.

**Comum aos dois:**

- TLS 1.3 com o **mesmo certificado autoassinado** (mesmo fingerprint SHA-256), SNI `arcantia.server`.
- O cliente valida o certificado por **fingerprint** (*pinning*). Na primeira vez, o launcher grava o
  fingerprint (TOFU); se ele mudar depois, a conexão é recusada e o jogador é avisado.
- Troca de chaves **somente `X25519MLKEM768`**: híbrido clássico + ML-KEM (pós-quântico). Clientes sem
  suporte não conectam. A assinatura do certificado continua ECDSA.
- Serialização: **postcard**. Enquadramento em stream: `u32 LE` (tamanho) + payload, no máximo 256 KiB.

## Portal de contas (TCP)

`AccountRequest { protocol_version, action }` → `AccountResponse`. Uma requisição por conexão, com tempo
limite de 10 s.

| `AccountAction` | Resposta de sucesso | Observações |
|---|---|---|
| `Status` | `Status(ServerStatus)` | nome, MOTD, jogadores/vagas, porta do jogo, cadastro aberto/convite, **regras** |
| `Register(Registration)` | `Registered { username }` | `Credentials` + `invite_code` opcional; senha com Argon2id no servidor |
| `Login(Credentials)` | `LoggedIn(LoginGrant)` | token de sessão (24 h) + personagem, se houver |
| `CreateCharacter(CharacterCreation)` | `CharacterCreated(Character)` | token + casa + corpo; uma vez por conta |

Erros (`AccountResponse::Error(AccountError)`): `VersionMismatch`, `InvalidUsername`, `InvalidPassword`,
`UsernameTaken`, `InvalidCredentials`, `RegistrationClosed`, `InvalidInviteCode`, `TooManyAttempts`,
`Banned`, `Unavailable`, `InvalidSession`, `CharacterExists`, `InvalidCharacter`, `AccountLocked`.
Depois de 5 senhas erradas a conta é bloqueada por um tempo, e há limite de tentativas por IP.

O token **nunca** é gravado pelo launcher em configuração. Ele vai só para o ticket local do mod
(`%LOCALAPPDATA%\arcantia\data\session.json`), que o mod apaga ao conectar. No banco, o servidor guarda só o
SHA-256 do token.

## Sessão de jogo (QUIC)

| Canal | QUIC | Tipos |
|---|---|---|
| Controle | 1 stream bidirecional (aberto pelo cliente) | `ClientMessage` / `ServerMessage` |
| Estado | datagramas (payload inteiro, < 1200 bytes) | `ClientDatagram` / `ServerDatagram` |

Keep-alive de 4 s e timeout de inatividade de 15 s.

```mermaid
sequenceDiagram
    participant L as Launcher
    participant A as Portal de contas (TCP 7777 ou 7778)
    participant M as Mod (no jogo)
    participant S as Servidor de jogo (UDP 7777)
    L->>A: Status / Register / Login
    A->>L: LoginGrant { session_token, character }
    opt conta nova
        L->>A: CreateCharacter { house, gender }
        A->>L: CharacterCreated
    end
    L->>M: ticket (session.json) + injeção da DLL
    M->>S: QUIC + TLS (fingerprint) → stream de controle
    M->>S: Hello { protocol_version, client_version, session_token }
    alt aceito
        S->>M: Welcome { player_id, character, players (até 100), rules, vitals, inventory, spells, world_time }
        S->>M: PlayerJoined × (restante da lista de jogadores online)
        S->>M: ChatHistory (últimas mensagens do chat, se houver)
        S-->>Outros: PlayerJoined
        opt personagem sem visual
            M->>S: SubmitLook { gender, look } (resultado do criador do jogo)
            S->>M: LookSaved / LookRejected
        end
        S->>M: NativeRules + Waypoints (v6: regras do mapa e pontos de viagem deste jogador)
        S->>M: EntitiesSpawned (criaturas/NPCs próximos, em lotes)
        S->>M: MapObjectsSpawned (v6: objetos do mapa próximos, em lotes)
        loop
            M-)S: ClientDatagram::State
            S-)M: ServerDatagram::Snapshot (jogadores próximos)
            S-)M: ServerDatagram::Entities (criaturas/NPCs próximos)
        end
        opt combate
            M->>S: CastSpell { spell, target }
            S->>M: SpellCast / Damaged / Died (para quem está perto) ou SpellRejected
        end
    else recusado
        S->>M: Rejected(RejectReason) e fecha
    end
```

O servidor descobre **quem é o jogador pelo token**. Apelido, casa, visual e posição inicial vêm do banco
(`Welcome.character`). Nada que o cliente diga sobre si é aceito sem validação.

## Mensagens

### Cliente → servidor (controle)

| Variante | Quando |
|---|---|
| `Hello(Hello)` | primeira mensagem da sessão: `protocol_version`, `client_version`, `session_token` |
| `StatusRequest` | consulta de status pelo canal QUIC (legado; o launcher usa o portal de contas) |
| `Chat { text }` | chat global (máx. 256 caracteres, limpo, validado e com limite de envio no servidor) |
| `Leave` | saída voluntária (dispara o save de logout) |
| `SubmitLook { gender, look }` | corpo e visual escolhidos no criador do jogo; aceito só se o personagem ainda não tem visual |
| `CastSpell { spell, target }` (v3) | o jogador lançou um feitiço no jogo; `spell` é o id do conteúdo (o mod traduz pelo `SpellInfo.effect`). O servidor valida existência, nível, recarga, alcance (a partir da posição que **ele** conhece), alvo e regras de PvP |
| `Respawn` (v3) | pedido para reaparecer depois de derrotado (após `[gameplay] respawn_secs`) |
| `Interact { entity }` (v3) | falar com um NPC próximo; resposta `Dialogue` |
| `BuyItem { npc, item, quantity }` (v3) | comprar na loja de um NPC próximo (1 a 99 unidades); resposta `PurchaseCompleted` + `Inventory` ou `PurchaseRejected` |
| `InteractObject { object }` (v6) | usar um objeto do mapa (porta, baú, ponto de viagem); o servidor confere distância, chave, nível e estado |
| `TravelTo { waypoint }` (v6) | viagem rápida para um ponto já descoberto (`validate::content_id`); resposta `Teleported` ou `Notice` |
| `MapExport { request, objects, done }` (v6) | resposta a `MapExportRequest`, em pedaços de até `MAP_EXPORT_CHUNK_MAX` = 256 `NativeObject` (`validate::native_object`); `done` no último |

### Servidor → cliente (controle)

| Variante | Quando |
|---|---|
| `Welcome(Welcome)` | `Hello` aceito: id, apelido, nome/MOTD, tick, até 100 jogadores online (o resto vem em seguida como `PlayerJoined`), **personagem do banco**, **regras**; v3: `vitals`, `level`, `experience`, `inventory`, `spells` (feitiços do servidor) e `world_time`; v5: `game_unlocks` (travas do jogo que o mod abre: nomes ou padrões com `*` e `!`, `validate::game_unlock`) |
| `Rejected(RejectReason)` | `VersionMismatch`, `ServerFull`, `InvalidSession`, `Banned`, `NoCharacter`, `ProtocolViolation` |
| `Status(ServerStatus)` | resposta a `StatusRequest` |
| `PlayerJoined` / `PlayerLeft` / `PlayerUpdated` | mudanças na lista de jogadores online (nome, casa, visual) |
| `Chat { from, text }` | chat (inclusive o do próprio remetente) |
| `Notice { text }` | aviso do servidor |
| `Kicked { reason }` | o servidor vai encerrar a conexão (expulsão, desligamento, login em outro lugar) |
| `LookSaved { gender, look }` / `LookRejected { reason }` | resposta a `SubmitLook` |
| `ExperienceGained { amount, total, level, reason }` (`amount` é `u64` desde a v4) | XP concedido, já com o rate pelo servidor (ex.: abate em PvP Enforced, criatura derrotada) |
| `SpellCast { caster, spell, target }` (v3) | alguém por perto lançou um feitiço (efeito visual) |
| `SpellRejected { spell, reason }` (v3) | o `CastSpell` do próprio jogador foi recusado (motivo legível) |
| `Damaged(DamageEvent)` (v3) | dano aplicado pelo servidor: origem, alvo, feitiço, valor e vida resultante |
| `VitalsChanged { actor, vitals }` (v3) | vida mudou sem dano (cura, regeneração) |
| `Died { actor, killer }` (v3) | jogador ou entidade derrotado |
| `Respawned { player_id, position, yaw, vitals }` (v3) | jogador reapareceu (o próprio cliente se teleporta) |
| `EntitiesSpawned(Vec<EntityInfo>)` / `EntitiesDespawned(Vec<EntityId>)` (v3) | criaturas/NPCs entrando/saindo da área de interesse, até `ENTITY_BATCH_MAX = 32` por mensagem |
| `Inventory(Inventory)` (v3) | inventário completo (ouro + itens) depois de qualquer mudança |
| `ItemsReceived { items, gold, reason }` (v3) | notificação de saque/compra |
| `Dialogue(Dialogue)` (v3) | falas e ofertas da loja de um NPC |
| `PurchaseCompleted { item, quantity, total_price }` / `PurchaseRejected { reason }` (v3) | resultado de `BuyItem` |
| `WorldTime(WorldTime)` (v3) | hora do dia (0–24), duração do dia e clima; no `Welcome`, a cada minuto e na troca de clima |
| `MapObjectsSpawned(Vec<MapObjectInfo>)` / `MapObjectsDespawned(Vec<MapObjectId>)` (v6) | objetos do mapa entrando/saindo da área de interesse ou do mapa, até `MAP_OBJECT_BATCH_MAX = 32` por mensagem |
| `MapObjectChanged { object, state }` (v6) | porta abriu/fechou/trancou ou baú saqueado/cheio de novo; só para quem conhece o objeto |
| `NativeRules(Vec<NativeRule>)` (v6) | regras sobre o que é nativo do jogo (lista completa, até 512); depois do `Welcome` e a cada publicação |
| `Waypoints(Vec<WaypointInfo>)` (v6) | pontos de viagem com `discovered` deste jogador (lista completa, até 512); depois do `Welcome`, a cada publicação e a cada descoberta |
| `Teleported { position, yaw, reason }` (v6) | o servidor mudou o jogador de lugar (teleporte do mapa, viagem rápida, painel, mod); o cliente obedece |
| `ZoneChanged(Option<ZoneInfo>)` (v6) | entrou numa zona (`Some`) ou saiu de todas (`None`) |
| `MapExportRequest { request, radius }` (v6) | o editor pede os objetos nativos em volta do jogador (raio em cm) |
| `ChatHistory(Vec<ChatEntry>)` (v4) | logo depois da entrada: até `CHAT_HISTORY_MAX = 100` mensagens, da mais antiga para a mais nova. `ChatEntry { nickname, text, sent_at }` (segundos UNIX) não tem `PlayerId`: o autor pode nem estar online |

### Regras do servidor (`ServerRules`)

Vão no `ServerStatus` (o launcher mostra antes de entrar) e no `Welcome` (o mod aplica):

| Campo | Valores |
|---|---|
| `pvp` | `NoPvp` (sem dano entre jogadores) · `Pvp` (duelos livres, sem recompensa) · `PvpEnforced` (abate dá XP) |
| `pvp_max_level_diff` (v4) | quantos níveis acima do matador a vítima pode estar para o abate render XP (0 = sem limite) |
| `exp_rate`, `loot_rate`, `spawn_rate` (v4, `f64`) | multiplicadores do servidor, só para exibição: o servidor já os aplica |

`ServerRules::rates_label()` e `kill_xp_label()` montam os textos usados no launcher, no painel e no console.

**XP por abate** (`PvpEnforced`): a diferença entre a experiência total da vítima e a do matador, vezes
`exp_rate`. Quem tem experiência igual ou menor, ou está além do limite de níveis, não rende nada
([ADR 0013](adr/0013-chat-e-rates.md)).

O **abate é decidido pelo servidor**. O cliente nunca informa "ganhei XP"; o XP só chega por
`ExperienceGained`.

### Chat global

- Todos os jogadores online recebem todas as mensagens, onde quer que estejam (não passa pela área de
  interesse). O remetente também recebe a própria mensagem de volta, que é a confirmação.
- O servidor limpa o texto (`validate::chat`): espaços das pontas, caracteres de controle, invisíveis e de
  inversão de direção. Vazio ou acima de 256 caracteres é recusado com `Notice`.
- Com `[mods]` ligado, uma linha que começa com `/` (`command_prefix`) é um comando: não é distribuída nem
  gravada. A resposta vem em `Notice`. Um mod também pode cancelar ou alterar mensagens ([mods.md](mods.md)).
- Limite de envio por **conta** (`[chat] flood_*`): sair e entrar não zera. O excesso é descartado e o
  jogador recebe um `Notice` por janela.
- O apelido nunca vem do cliente: o servidor manda o `PlayerId` de quem está na sessão.

### Combate, entidades e economia (v3)

Tipos em `arcantia_protocol::gameplay`. Princípio: **o cliente relata intenções, o servidor decide**.

- `Actor` = `Player(PlayerId)` ou `Entity(EntityId)`; `Target` = `Caster`, `Player`, `Entity` ou `Point(Vec3)`.
- Feitiços (`SpellInfo`) e itens são **conteúdo do servidor** (`content/`). Ids seguem `validate::content_id`
  (`a-z`, `0-9`, `_`, até 64).
- Vida (`Vitals`), dano, abates, XP, saque, ouro e estoque das lojas são calculados só no servidor e
  persistidos no banco dele. Um abate de jogador alimenta as regras de `pvp_mode` (`ExperienceGained` no
  `PvpEnforced`).
- Criaturas e NPCs têm id atribuído pelo servidor ao subir o mundo (`EntityId`); o `archetype` é a classe
  do jogo que o mod usa para representá-los.

Comportamento do servidor (referência para o mod):

- `SpellInfo.effect` é a classe nativa do feitiço no jogo, confirmada no dump (ex.: `ConfringoSpellTool`,
  `IncendioSpellTool`); o mod reconhece o lançamento por ela e envia o `id` correspondente.
- Alcance: medido da última posição que o servidor conhece do lançador, com folga de 15% + 150 cm.
- `SpellCast` não volta para quem lançou; a recusa chega como `SpellRejected` com motivo em pt-BR.
- `Target::Point` serve só ao efeito visual: acertos em alguém devem vir como `Player`/`Entity`.
- `Respawn` antes de `respawn_secs` fica pendente; o `Respawned` chega quando o tempo vencer. Depois de
  reaparecer, o jogador fica protegido por `respawn_protection_secs` (lançar feitiço de dano encerra a proteção).
- XP, ouro e saque de uma criatura vão para quem deu o golpe final.
- `Interact` longe do NPC responde com `Notice` pedindo para chegar mais perto.
- Os ids de entidade são estáveis enquanto o servidor estiver ligado. Os estados de entidade vão por
  datagrama quando mudam e, de todas as conhecidas, uma vez por segundo. `EntitiesSpawned` é enviado em
  lotes (até 4 por passada de visibilidade, 4 vezes por segundo) e só quando a fila de saída tem folga.

### Mapa do servidor (v6)

Tipos em `arcantia_protocol::world_map`; formato do mapa, regras e números em [map.md](map.md). Princípio: o **mapa do
servidor é a fonte de verdade**; o mod materializa e obedece.

- `MapObjectInfo { id, name, kind, transform, interactive }`. `MapObjectKind` = `Prop { archetype, collision }`,
  `Door { archetype, state }`, `Chest { archetype, opened }`, `Teleport { radius, archetype }`,
  `Waypoint { waypoint, archetype }`, `Label { text, color }`. `archetype` é um nome de classe do jogo, validado no
  cliente (o servidor só confere o formato).
- **Ids estáveis:** o mesmo `id` do TOML (por tipo) tem sempre o mesmo `MapObjectId` enquanto o servidor estiver
  ligado. Numa nova publicação, o que mudou chega como `MapObjectsDespawned` seguido de `MapObjectsSpawned` com o
  mesmo id: o mod deve destruir e recriar.
- **Área de interesse:** entra a até `view_distance`, sai depois de `view_distance × 1,1` (histerese), no máximo
  1.024 por jogador; até 4 lotes de 32 por passada (~4 Hz) e só com folga na fila de saída.
- **Estado por jogador:** `Chest.opened` no `MapObjectsSpawned` já vem como o jogador deve ver (baú não
  compartilhado aparece aberto só para quem saqueou); portas têm um estado só para todos (`DoorState`).
- `NativeRule { class, center, radius, action }`: `class` com `*` opcional (`validate::class_pattern`); `radius = 0` =
  o mapa todo; `action` = `Keep` | `Hide` | `Passable`. Vale a de menor raio; empate = a última. Aplicadas pelo mod
  **antes** da regra padrão; nenhum ator nativo é destruído.
- `InteractObject` longe (mais de 400 cm da posição que o **servidor** conhece) responde "Chegue mais perto.". Recusas
  (porta trancada, nível, baú vazio, ponto não descoberto, viagem em combate) chegam como `Notice` em pt-BR.
- **Teleporte:** `Teleported` só chega depois que o servidor já mudou a posição. Até o cliente mandar um estado a até
  15 m do destino (ou por 5 s), estados longe do destino são ignorados (são datagramas de antes do teleporte); não
  há correção nem expulsão. O mod deve teleportar o personagem local e seguir mandando estados normalmente.
- **Importação:** `MapExportRequest` → `MapExport` em pedaços; o servidor só aceita os pedaços do jogador e do
  `request` pedidos, soma no máximo `MAP_EXPORT_MAX` = 20.000 e desiste depois de 60 s ou se o jogador sair.
- Tamanhos: lote de 32 objetos, 512 regras nativas e o pedaço de exportação cabem em `MAX_FRAME_SIZE` (teste
  `map_messages_roundtrip_and_fit` em `codec.rs`).

### Datagramas

- `ClientDatagram::State(PlayerState)`: `seq` crescente, posição, rotação e velocidade (cm, graus, cm/s),
  `MovementMode` e `flags` (`state_flags::*`). O servidor descarta `seq` antigo e estados inválidos
  (`validate::player_state`).
- `ServerDatagram::Snapshot { tick, players }`: até 16 jogadores por datagrama. Com mais jogadores
  visíveis, vários datagramas no mesmo tick.
- `ServerDatagram::Entities { tick, entities }` (v3): posição, direção e `EntityAction` das criaturas/NPCs
  que o jogador conhece, até 32 por datagrama (teste em `codec.rs`).

### Área de interesse (mundo público)

O servidor é um **mundo único** (até 1000 jogadores por padrão, configurável), sem salas.

- A **lista de jogadores online** (`PlayerInfo`: nome, casa e visual) é global e muda pouco: chega pelo
  `Welcome` mais os `PlayerJoined` seguintes, e depois por eventos. O `Welcome` leva no máximo 100
  jogadores para caber num quadro de controle mesmo com o servidor cheio.
- O **estado a cada tick** (snapshots) é filtrado: cada jogador recebe só quem está a até
  `view_distance` cm, no máximo `max_visible_players`, com os mais próximos primeiro. O cálculo usa
  uma grade espacial (`world/interest.rs`). Isso mantém a banda por jogador constante com 1000 online.
- Os **eventos de combate** seguem a mesma área: `SpellCast`, `Damaged` e `VitalsChanged` chegam aos
  envolvidos e a quem recebe os estados do ator; `Died` e `Respawned` de jogador, a todos a até
  `view_distance`. O cliente pode receber evento de um ator que não conhece (ignore o que não souber
  mostrar).

## Arquivos locais launcher ↔ mod (`arcantia_protocol::handoff`)

| Arquivo (`%LOCALAPPDATA%\arcantia\data\`) | Quem grava | Conteúdo |
|---|---|---|
| `session.json` | launcher | `LaunchTicket { server_address, cert_fingerprint, username, session_token, created_at }`; validade de 10 min, apagado pelo mod ao conectar |
| `mod-status.json` | mod | `ModStatus { stage, message, pid, updated_at }`, que o launcher mostra ao jogador |

## Regras de evolução

1. postcard codifica enums pelo **índice**: reordenar ou remover variantes, ou mudar campos, é
   **incompatível**.
2. Mudança incompatível ⇒ incrementar `PROTOCOL_VERSION` e atualizar este documento. O servidor recusa
   versões diferentes (`VersionMismatch`) nos dois canais.
3. Variantes novas sempre **no final** do enum. Campos novos em structs são mudança incompatível.
4. Mantenha os testes de tamanho em `codec.rs` (16 jogadores ou 32 entidades por datagrama em menos de
   1200 bytes; lote de 32 entidades e mensagens do mapa bem abaixo de `MAX_FRAME_SIZE`).

### Histórico

| Versão | Mudanças |
|---|---|
| 1 | sessão QUIC com apelido/senha no `Hello` |
| 2 | portal de contas TCP (cadastro/login/personagem), `Hello` com token, personagem e visual do banco, `SubmitLook`, `ServerRules` (PvP), `ExperienceGained`, troca de chaves pós-quântica |
| 3 | combate (`CastSpell`, `Damaged`, `Died`, `Respawn`), criaturas e NPCs (`EntitiesSpawned`, `ServerDatagram::Entities`), inventário, saque e lojas (`Interact`, `Dialogue`, `BuyItem`), hora do dia e clima (`WorldTime`); `Welcome` com vida, nível, XP, inventário, feitiços e relógio |
| 4 | histórico do chat (`ChatHistory`), rates e limite de níveis em `ServerRules` (sai `pvp_kill_xp`), `ExperienceGained.amount` em 64 bits |
| 5 | `SubmitLook`/`LookSaved` levam o corpo (`Gender`) escolhido no criador do jogo, que substitui o marcado no launcher; `Welcome.game_unlocks`: travas do jogo que o servidor libera (menus, feitiços de uso geral, viagens) |
| 6 | mapa do servidor: `InteractObject`, `TravelTo`, `MapExport` (cliente); `MapObjectsSpawned`/`Despawned`, `MapObjectChanged`, `NativeRules`, `Waypoints`, `Teleported`, `ZoneChanged`, `MapExportRequest` (servidor); tipos em `world_map` |
