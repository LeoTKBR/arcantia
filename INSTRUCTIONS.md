# Arcantia: manual de quem cria para o próprio servidor

> **English.** This guide is written in Brazilian Portuguese. It is the complete, hands-on manual for server owners
> and developers who want to build their own content on top of Arcantia (ARCANTIA), the Hogwarts Legacy multiplayer
> project: server configuration, custom creatures/NPCs/items/spells, the server map editor, JavaScript server mods
> (including mods that build on other mods), what the server can change in the game client, and how to extend the
> Rust code in a fork. Everything listed here exists in the current version; what does not exist yet is listed in
> section 11.

Este arquivo responde a uma pergunta: **"o que eu consigo criar no meu servidor, e como?"**. Ele vale para a versão
atual do código (protocolo **v6**, API de mods **1**). Tudo o que aparece aqui existe: cada campo, função, evento,
permissão, tecla e caminho foi conferido no código. O que ainda não existe está na
[seção 11](#11-ainda-não-é-possível-e-como-seria-feito).

> **Dois "mods" diferentes.** Neste projeto, a palavra aparece com dois sentidos:
> - o **mod do cliente** é a DLL (`arcantia_mod.dll`) que o launcher injeta no jogo de cada jogador;
> - os **mods do servidor** são scripts JavaScript que o dono instala na pasta `mods/` do servidor.
>
> Quando este guia disser só "mod", o contexto deixa claro. Na seção 6, é sempre o mod do servidor.

## Índice

1. [Como o ecossistema funciona](#1-como-o-ecossistema-funciona)
2. [Primeiros passos do dono do servidor](#2-primeiros-passos-do-dono-do-servidor)
3. [Configuração (`server.toml`)](#3-configuração-servertoml)
4. [Conteúdo customizado (`content/`)](#4-conteúdo-customizado-content)
5. [Mapa do servidor (`mapa/`)](#5-mapa-do-servidor-mapa)
6. [Mods do servidor (JavaScript)](#6-mods-do-servidor-javascript)
7. [O que o servidor muda no cliente](#7-o-que-o-servidor-muda-no-cliente)
8. [Estendendo em código (fork)](#8-estendendo-em-código-fork)
9. [Testar](#9-testar)
10. [Publicar e compartilhar](#10-publicar-e-compartilhar)
11. [Ainda não é possível (e como seria feito)](#11-ainda-não-é-possível-e-como-seria-feito)
12. [Como este arquivo é mantido](#12-como-este-arquivo-é-mantido)
13. [Glossário](#13-glossário)

---

## 1. Como o ecossistema funciona

### 1.1 Quem decide o quê

O Hogwarts Legacy é um jogo de um jogador só: ele não tem rede. O Arcantia acrescenta três peças:

| Peça | O que faz |
|---|---|
| **Servidor** (`arcantia-server`, ou o painel `arcantia-host` no Windows) | É a **autoridade** e a **fonte de verdade**. Guarda contas, personagens, posição, XP, inventário e ouro. Decide dano, abate, saque, compra, porta aberta e teleporte |
| **Launcher** (`arcantia-launcher`) | O jogador escolhe o servidor, entra na conta e abre o jogo com o mod |
| **Mod do cliente** (`arcantia_mod.dll`) | Dentro do jogo, **aplica** o que o servidor manda (bonecos dos outros jogadores, criaturas, objetos do mapa, hora, teleportes) e **relata** o que o jogador fez (posição, feitiço lançado, "usei este objeto") |

A regra de ouro: **o servidor decide, o cliente só executa e relata.** O servidor revalida tudo o que chega do
cliente (posição, distância, nível, recarga, permissão). Por isso, tudo o que você cria vive **no servidor**. Os
jogadores não instalam nada além do launcher. O que você muda aparece para todos que entram no seu servidor.

O mundo é **público e único**: não há salas nem "lobby". Todos os jogadores estão no mesmo mundo, e cada um recebe
o que está perto dele (a "área de interesse").

### 1.2 Os três níveis de customização

| Nível | Precisa saber | Onde | O que dá para fazer |
|---|---|---|---|
| **1. Sem programar** | Editar arquivos de texto (TOML) ou usar o painel | `server.toml`, `content/`, `mapa/` e o painel | Regras (PvP, XP, rates, vida, clima, chat), criaturas, NPCs com loja, itens, feitiços, spawns, objetos, portas, baús, teleportes, viagem rápida, zonas, o que é nativo do jogo, nascimento |
| **2. Mods em JavaScript** | JavaScript básico | `mods/<id>/` | Comandos de chat, reações a eventos (entrar, morrer, abrir baú, entrar em zona), dar itens e ouro, teleportar, abrir e trancar portas, mudar hora e clima, criar criaturas, guardar dados, mods que usam outros mods |
| **3. Código Rust num fork** | Rust, e o projeto | `crates/` | Tipos novos de conteúdo, objetos novos no mapa, funções novas para os mods, mensagens novas para o cliente, funções novas do jogo, tabelas no banco, opções novas |

Comece pelo nível mais baixo que resolve. Uma loja é conteúdo (nível 1). "Dar uma poção a quem derrota o troll" é um
mod (nível 2). "Uma alavanca que move uma ponte" é código (nível 3), porque precisa de um objeto novo no mapa e de uma
função nova do jogo no cliente.

### 1.3 Quero fazer X: onde e como

| Quero... | Nível | Onde | Seção |
|---|---|---|---|
| Mudar nome, mensagem de boas-vindas, máximo de jogadores | 1 | `server.toml` ou painel → Configurações | [3](#3-configuração-servertoml) |
| Ligar PvP, mudar a curva de XP ou os rates | 1 | `server.toml` (`[gameplay]`, `[rates]`) ou painel | [3](#3-configuração-servertoml) |
| Fechar o cadastro ou exigir convite | 1 | `server.toml` + painel → Moderação | [3.4](#34-cadastro-convites-e-moderação) |
| Criar um monstro com saque | 1 | `content/` (`[[creature]]` + `[[item]]` + `[[spawn]]`) | [4](#4-conteúdo-customizado-content) |
| Criar um NPC que vende itens | 1 | `content/` (`[[npc]]` com `role = "merchant"` e `shop`) | [4.4](#44-npcs-e-lojas-npc) |
| Criar um feitiço de dano ou de cura | 1 | `content/` (`[[spell]]`) | [4.6](#46-feitiços-spell) |
| Pôr caixotes, uma placa, uma porta trancada, um baú | 1 | `mapa/` (`[[object]]`) ou painel → Mapa | [5](#5-mapa-do-servidor-mapa) |
| Criar um teleporte ou um ponto de viagem rápida | 1 | `mapa/` (`[[teleport]]`, `[[waypoint]]`) | [5.5](#55-navegação-e-teleportes-origem--alcance--destino), [5.6](#56-viagem-rápida-waypoint) |
| Criar uma área segura, uma arena PvP, um ponto de renascer | 1 | `mapa/` (`[[zone]]`) | [5.7](#57-zonas-zone) |
| Esconder ou deixar atravessável algo do jogo | 1 | `mapa/` (`[[native]]`) | [5.10](#510-o-que-é-nativo-do-jogo-native) |
| Escolher onde personagens novos nascem | 1 | `mapa/` (`[[player_spawn]]`) | [5.9](#59-nascimento-player_spawn) |
| Criar um comando `/algo` | 2 | `mods/` | [6.8](#68-comandos-de-chat) |
| Dar um prêmio quando alguém derrota uma criatura | 2 | `mods/` (evento `entityDied`) | [6.11](#611-exemplos-completos-passo-a-passo) |
| Abrir um portão só à noite | 2 | `mods/` (`tickMinute` + `arcantia.map.setDoor`) | [6.11](#611-exemplos-completos-passo-a-passo) |
| Filtrar palavrões no chat | 2 | `mods/` (evento `chat` + permissão `chat.filter`) | [6.5](#65-eventos) |
| Comandos de moderador (`/expulsar`) | 2 | `mods/` (`permission: "moderator"` + `players.kick`) | [6.8](#68-comandos-de-chat) |
| Um sistema de pontos que outros mods usam | 2 | `mods/` (`arcantia.exports` + `dependencies`) | [6.10](#610-mods-de-mods-mods-que-usam-outros-mods) |
| Um tipo novo de objeto no mapa, mensagem nova ao cliente, função nova do jogo | 3 | fork | [8](#8-estendendo-em-código-fork) |

---

## 2. Primeiros passos do dono do servidor

### 2.1 O pacote do servidor

O pacote do Windows (`arcantia-server-<versão>-windows.zip`, gerado em `builds\server` pelo `build.bat`) tem:

| Arquivo ou pasta | O que é | Quem mexe |
|---|---|---|
| `arcantia-host.exe` | Painel gráfico: inicia e para o servidor, jogadores, moderação, chat, mods, **editor do mapa**, desempenho, configurações e registro | — |
| `arcantia-server.exe` | O mesmo servidor, sem janela (console) | — |
| `iniciar-servidor-console.bat` | Chama `arcantia-server.exe --config server.toml` | — |
| `liberar-firewall.bat` | Libera as portas no Firewall do Windows | — |
| `server.toml` | **Sua** configuração | você |
| `content\` | **Seu** conteúdo: criaturas, NPCs, itens, feitiços, spawns | você |
| `mapa\` | **Seu** mapa (o editor grava `mapa\mundo.toml`) | você e o editor |
| `mods\` | **Seus** mods. Não vem no pacote: crie a pasta quando instalar o primeiro | você |
| `data\` | Criado na primeira execução: certificado TLS (`data\tls`), MySQL (`data\mysql`), registros (`data\logs`), chave mestra (`data\keys`) | o servidor |
| `mysql\` | MySQL gerenciado que o servidor sobe sozinho | — |
| `modelos\` | Cópia **sempre nova** de `server.toml`, `content\`, `mapa\` e `mods\` de exemplo, para comparar | — |
| `LEIA-ME.txt`, `LICENSE-MIT`, `LICENSE-APACHE`, `TERMOS-DE-USO.md`, `AVISO-LEGAL.md` | Instruções, licenças e termos | — |

No Linux, `sh ./build.sh` gera `builds/server-linux` (e um `.tar.gz`) com `arcantia-server`, `iniciar-servidor.sh`,
`arcantia-server.service` e as mesmas pastas `content/`, `mapa/`, `modelos/` e `server.toml`.

**O que o build nunca sobrescreve.** Ao atualizar o pacote por cima de um servidor existente, o `build.bat` mantém
`data\`, `server.toml`, `content\` e `mapa\` (se já existirem) e nunca cria nem altera `mods\`. Os exemplos novos vão
só para `modelos\`. Executáveis, scripts, LEIA-ME e licenças são trocados a cada build. Mesmo assim, **faça backup de
`data\`** (banco e certificado) antes de atualizar.

### 2.2 Subir pela primeira vez

1. Extraia o pacote numa pasta própria.
2. Windows: abra `arcantia-host.exe` e clique em **INICIAR SERVIDOR**. Linux: siga o `LEIA-ME.txt` do pacote.
3. A porta padrão é **7777** (UDP para o jogo e TCP para as contas; a porta 7778 TCP é a reserva das contas). O
   servidor tenta abrir a porta no roteador sozinho (UPnP, NAT-PMP ou PCP). O cartão **Como entrar**, na aba Painel,
   mostra o endereço e o que fazer se não der.
4. Passe o endereço aos jogadores. Eles adicionam o servidor no launcher, que grava o fingerprint do certificado no
   primeiro acesso.

### 2.3 Onde ficam os arquivos

- Sem `--config`, o servidor usa o `server.toml` **ao lado do executável** e o cria a partir do modelo se faltar.
- Caminhos relativos do `server.toml` (`data_dir`, `content_dir`, `map_dir`, `[mods] dir`, `[database] mysql_dir`) são
  resolvidos a partir da **pasta do `server.toml`**, não da pasta de onde você rodou o programa.
- No repositório, os exemplos ficam em `config/`: `config/server.example.toml`, `config/content/`, `config/mapa/` e
  `config/mods/`.

### 2.4 O que vale na hora e o que exige reiniciar

| Mudança | Quando vale |
|---|---|
| `server.toml` (qualquer opção) | Ao **reiniciar** o servidor. O painel avisa: "Reinicie o servidor para aplicar." |
| `content/` | Ao **reiniciar** |
| `mapa/` pelo editor do painel | **Na hora**, com **Publicar** (sem reiniciar). Salvar sem publicar vale no próximo início |
| `mapa/` editado à mão | Ao reiniciar, ou no painel: **⟳ Recarregar** e depois **Publicar** |
| Ligar/desligar um mod (aba Mods) | **Na hora** |
| Código de um mod | Ao clicar em **Recarregar** (um mod) ou **Recarregar todos** na aba Mods. Não há recarga automática |
| `[mods.permissions]` e as outras opções de `[mods]` | Ao reiniciar |
| Banir, convidar, expulsar, aviso global, salvar agora | Na hora (painel) |

---

## 3. Configuração (`server.toml`)

O modelo comentado, com todas as opções, é o [`config/server.example.toml`](config/server.example.toml). O
servidor também o imprime: `arcantia-server --print-default-config`.

**Regras gerais:**

- Uma chave que falta fica com o valor padrão.
- Uma chave **desconhecida** (erro de digitação) impede o servidor de subir. Isso é de propósito: um `max_playres`
  ignorado em silêncio seria pior.
- O servidor confere os valores ao subir e para no **primeiro** erro, com uma mensagem como
  `tick_rate deve estar entre 1 e 60`.
- No painel (**Configurações**), o arquivo é gravado preservando os seus comentários, e os valores passam pelas
  mesmas regras do servidor antes de gravar.

### 3.1 Raiz do arquivo

| Chave | Padrão | O que faz |
|---|---|---|
| `name` | `"Servidor ARCANTIA"` | Nome na lista do launcher (não pode ser vazio) |
| `motd` | `"Bem-vindo a Hogwarts!"` | Mensagem ao entrar |
| `bind` | `"0.0.0.0:7777"` | Endereço e porta do jogo |
| `accounts_port` | porta do jogo + 1 | Porta TCP de reserva do portal de contas |
| `max_players` | `1000` | Jogadores ao mesmo tempo |
| `tick_rate` | `20` | Atualizações por segundo (1 a 60) |
| `registration_open` | `true` | Permite criar conta pelo launcher |
| `invite_code` | — | Código fixo exigido no cadastro |
| `invite_only` | `false` | Cadastro só com convite (o código fixo ou um convite do painel) |
| `banned_usernames` | `[]` | Nomes que não podem criar conta nem entrar |
| `tls_signature` | `"ecdsa-p256"` | `"ecdsa-p256"` ou `"ml-dsa-65"`. Só vale quando o certificado é criado |
| `upnp` | `true` | Abre a porta no roteador |
| `discover_public_ip` | `true` | Descobre o IP público |
| `public_address` | — | Endereço divulgado (domínio ou túnel): `host`, `host:porta`, `host:porta/porta` ou `host:porta/host2:porta2` |
| `data_dir` | `"data"` | Certificado, MySQL, registros, chave mestra |
| `content_dir` | `"content"` | Pasta do conteúdo ([seção 4](#4-conteúdo-customizado-content)) |
| `map_dir` | `"mapa"` | Pasta do mapa ([seção 5](#5-mapa-do-servidor-mapa)) |

### 3.2 `[gameplay]`: combate, progressão e vida

| Chave | Padrão | O que faz |
|---|---|---|
| `pvp_mode` | `"no_pvp"` | `"no_pvp"` (ninguém fere ninguém), `"pvp"` (duelos livres, sem recompensa) ou `"pvp_enforced"` (combate livre; derrotar quem tem mais XP rende XP) |
| `pvp_max_level_diff` | `5` | Em `pvp_enforced`: até quantos níveis acima a vítima pode estar para o abate render XP (0 = sem limite) |
| `level_xp_base` | `100` | A barra do nível N vai de 0 a `base × N²` |
| `max_level` | `40` | Nível máximo (1 a 1000) |
| `view_distance` | `20000.0` | Alcance de visão, em cm (200 m) |
| `max_visible_players` | `64` | Jogadores próximos que cada um recebe |
| `max_visible_entities` | `64` | Criaturas e NPCs que cada um recebe |
| `simulate_creatures` | `true` | Liga a IA das criaturas |
| `game_unlocks` | 24 padrões | Travas do jogo liberadas para todos (menus, feitiços do dia a dia, vassoura, viagem rápida nativa). `*` é curinga e `!` no início exclui. Ex.: `"Spell_Lumos"`, `"FT_HW_*"`, `"!*Test*"` |
| `player_base_health` | `500.0` | Vida no nível 1 |
| `player_health_per_level` | `25.0` | Vida a mais por nível |
| `player_regen_per_sec` | `5.0` | Vida por segundo fora de combate (0 = sem regeneração) |
| `respawn_secs` | `10` | Espera antes de reaparecer |
| `respawn_protection_secs` | `5` | Imunidade depois de reaparecer |
| `respawn_point` | — | `[x, y, z]` fixo de reaparecimento |
| `starting_gold` | `100` | Ouro de um personagem novo |

**Onde o jogador reaparece**, nesta ordem: o `respawn` da zona onde caiu → o nascimento padrão do mapa →
`respawn_point` → onde caiu.

**XP.** Hoje, XP vem de duas fontes: derrotar criaturas (campo `experience` da criatura × `[rates] exp`, para quem
deu o golpe final) e PvP em `pvp_enforced`. Não há XP por feitiço, baú ou missão, e mods não dão XP
([seção 11](#11-ainda-não-é-possível-e-como-seria-feito)).

### 3.3 `[rates]`, `[chat]`, `[world]` e `[persistence]`

| Seção | Chave | Padrão | O que faz |
|---|---|---|---|
| `[rates]` | `exp` | `1.0` | Multiplica toda a XP (0 a 1000; 0 desliga) |
| | `loot` | `1.0` | Multiplica a chance de itens e o ouro (criaturas e baús) (0 a 100) |
| | `spawn` | `1.0` | Velocidade de renascimento das criaturas (0.01 a 100; NPCs não mudam) |
| `[chat]` | `history_on_join` | `50` | Mensagens antigas que quem entra recebe (0 a 100) |
| | `flood_max_messages` | `5` | Mensagens permitidas por janela |
| | `flood_window_secs` | `10` | Tamanho da janela antiflood |
| | `retention_days` | `0` | Dias que o chat fica no banco (0 = para sempre) |
| `[world]` | `day_length_minutes` | `48.0` | Minutos reais por dia de jogo (0 para o relógio) |
| | `start_hour` | `9.0` | Hora ao ligar (a hora não é salva entre reinícios) |
| | `dynamic_weather` | `true` | Sorteia o clima |
| | `weather_change_minutes` | `20` | Minutos entre sorteios |
| | `start_weather` | `"clear"` | `clear`, `cloudy`, `rain`, `storm`, `fog` ou `snow` |
| `[world.weather_weights]` | `clear`, `cloudy`, `rain`, `storm`, `fog`, `snow` | 50, 25, 15, 5, 5, 0 | Chance relativa de cada clima |
| `[persistence]` | `autosave_interval_secs` | `3600` | Save automático (60 a 86 400) |
| | `save_on_login`, `save_on_logout`, `save_on_shutdown` | `true` | Quando salvar a posição |
| | `history_retention_days` | `30` | Histórico de saves |

`[database]`: `mode = "managed"` (o servidor sobe o próprio MySQL, porta `3307`), `"external"` (com
`url = "mysql://usuario:senha@host:porta/banco"`) ou `"memory"` (sem banco: tudo some ao reiniciar; **só para
testes**).

`[mods]` está na [seção 6.2](#62-instalar-ligar-desligar-e-limitar).

### 3.4 Cadastro, convites e moderação

- `registration_open = false` fecha o cadastro (nem convite resolve).
- `invite_only = true` ou um `invite_code` exige convite. Na aba **Moderação** do painel, **Gerar convite** cria
  códigos de uso único no formato `XXXX-XXXX-XXXX`, com validade (1 a 365 dias). O código aparece uma vez só.
- **Banir** (aba Jogadores ou Moderação): motivo obrigatório, permanente ou por tempo. Fica no banco, não no TOML.
  **Desbanir** na lista "Banimentos ativos".
- **Expulsar** (aba Jogadores): o jogador pode voltar.
- **Aviso global** (aba Moderação → **Enviar a todos**).
- Papéis de conta: `player`, `moderator` e `admin`. Hoje o painel não atribui papel; para os comandos de mods, liste as
  contas em `[mods] admins = ["apelido"]` ([seção 6.8](#68-comandos-de-chat)).
- Não há comandos de chat embutidos de moderação (`/kick`, `/ban`) nem "silenciar". Você cria os seus com um mod.

### 3.5 Validar sem estragar nada

- Não existe um comando "só conferir a configuração". Para testar, suba o servidor: se algo estiver errado, ele não
  sobe e diz o que é (no console, ou na aba Configurações/Registro do painel).
- Erro de configuração aparece só no console; ele não vai para `data\logs`, porque os registros começam depois.
- Para experimentar sem risco, use o servidor de teste da [seção 9](#9-testar), com banco em memória.

---

## 4. Conteúdo customizado (`content/`)

Referência completa dos campos: [`config/content/README.md`](config/content/README.md). Exemplos que validam:
`config/content/{criaturas,npcs,itens,feiticos,spawns}/exemplos.toml`.

### 4.1 Como a pasta é lida

- O servidor lê **todos** os `.toml` da pasta `content_dir` e das subpastas, em ordem alfabética do caminho.
- A organização em pastas é livre. A convenção é `criaturas/`, `npcs/`, `itens/`, `feiticos/` e `spawns/`. Um mesmo
  arquivo pode misturar tipos.
- Cada tipo é uma lista de tabelas: `[[creature]]`, `[[npc]]`, `[[item]]`, `[[spell]]` e `[[spawn]]`.
- **Ids**: só `a-z`, `0-9` e `_`, até 64 caracteres. Únicos no servidor inteiro, por tipo (criaturas e NPCs dividem
  o mesmo espaço de ids). Repetir dá `item "x" já definido em <outro arquivo>`.
- **Campo desconhecido é erro.** Um `helth = 5` impede o servidor de subir.
- Todos os erros são listados de uma vez, com o arquivo, a entrada e o campo:
  `conteúdo inválido:` e um item por erro, como `criatura "x": leash_radius deve ser >= aggro_radius`.
- **Unidades**: distâncias e posições em **centímetros** (100 = 1 m), tempos em **segundos**.
- **Lido só ao iniciar.** Mudou o conteúdo, reinicie o servidor (no painel: **PARAR** e **INICIAR**).
- Limites: 64 feitiços e 256 itens no total.

**Referências entre tipos:**

- `[[spawn]] entity` precisa ser o id de uma criatura ou NPC (de qualquer arquivo).
- `loot.item` (criatura) e `shop.item` (NPC) deveriam apontar para um `[[item]]`. Se não apontarem, **não é erro**: o
  servidor cria um "item implícito" com `name` igual ao id e avisa no registro (`usando item implícito`). Declare os
  itens para ter nomes bonitos.

### 4.2 Escolher um `archetype` (a classe do jogo)

`archetype` diz **com que cara** o cliente desenha a criatura ou o NPC. É o nome curto de uma classe do jogo, com
`_C` no fim (ex.: `BP_Troll_Forest_C`).

- **Pessoas**: `Classe:Personagem`. O segundo nome escolhe a aparência. Ex.: `BP_Student_C:LeonaPeck`. Os personagens
  `LeonaPeck`, `AugustusHill` e `ThaddeusTravers` foram conferidos no jogo.
- **Criaturas**: veja a tabela de classes em [`config/content/README.md`](config/content/README.md#modelos-archetype)
  (trolls, lobos, aranhas, duendes e outros). Só as classes dos arquivos de exemplo foram testadas no jogo.
- **Procurar outras** (precisa do repositório):
  ```bash
  cargo run -p arcantia-sdk-gen -- find "BP_Wolf" --limit 200
  cargo sdk-inspect Biped_Player
  ```
- **Classe que não existe:** o servidor sobe normalmente, mas a criatura não aparece para os jogadores. O registro do
  mod do cliente (`%LOCALAPPDATA%\arcantia\data\logs`) diz qual classe faltou.
- O servidor **não** confere se a classe existe: ele não conhece a memória do jogo. Quem confere é o cliente.

### 4.3 Criaturas (`[[creature]]`)

| Campo | Obrig. | Padrão | O que faz |
|---|---|---|---|
| `id` | sim | — | Identificador |
| `name` | sim | — | Nome exibido (até 64 bytes; acentos contam 2) |
| `archetype` | sim | — | Classe do jogo ([4.2](#42-escolher-um-archetype-a-classe-do-jogo)) |
| `level` | não | `1` | 1 a 100. Pesa no dano (±5% por nível de diferença, entre 50% e 150%) |
| `health` | sim | — | Vida (> 0) |
| `attitude` | não | `"hostile"` | `"hostile"` (ataca quem chega perto), `"neutral"` (só revida), `"friendly"` (nunca ataca) |
| `scale` | não | `1.0` | Tamanho (0.1 a 10) |
| `speed` | não | `300.0` | Velocidade em cm/s |
| `aggro_radius` | não | `1500.0` | Distância em que uma criatura hostil percebe o jogador |
| `leash_radius` | não | `4000.0` | Distância da "casa" em que ela desiste e volta (≥ `aggro_radius`) |
| `respawn_secs` | não | `300` | Tempo para renascer (dividido por `[rates] spawn`, mínimo de 6 s) |
| `damage` | sim | — | `{ min, max }` do golpe básico (a cada 2 s, corpo a corpo) |
| `resistances` | não | `{}` | Por escola de feitiço, de 0 a 1. Ex.: `{ fogo = 0.5 }` = metade do dano de fogo |
| `abilities` | não | `[]` | Golpes especiais (abaixo) |
| `loot` | não | `[]` | Saque (abaixo) |
| `gold` | não | `{0,0}` | `{ min, max }` de ouro |
| `experience` | não | `0` | XP para quem deu o golpe final |
| `tags` | não | `[]` | Livre. Hoje nenhum código usa |

`[[creature.abilities]]`: `id`, `name` (opcional), `damage`, `range` (cm), `cooldown_secs` e `school` (opcional;
hoje sem efeito). A IA usa a habilidade pronta de **maior dano** dentro do alcance; habilidade com `damage = 0` nunca é
usada.

`[[creature.loot]]`: `item`, `chance` (0 a 1), `min` e `max` (padrão 1; `0 ≤ min ≤ max` e `max ≥ 1`: com `min = 0` o
sorteio pode dar nada). A chance é multiplicada por `[rates] loot`.

**Exemplo completo** (um lobo com saque, que você pode copiar para `content/criaturas/lobos.toml`):

```toml
[[item]]
id = "presa_de_lobo"
name = "Presa de Lobo"
description = "Troféu de caça."
max_stack = 50

[[creature]]
id = "lobo_cinzento"
name = "Lobo Cinzento"
archetype = "BP_Wolf_C"          # classe do jogo (tabela em config/content/README.md)
level = 6
health = 420.0
attitude = "hostile"
speed = 450.0                    # cm/s
aggro_radius = 1500.0            # 15 m
leash_radius = 4000.0            # desiste a 40 m de casa
respawn_secs = 180
damage = { min = 12.0, max = 22.0 }
resistances = { gelo = 0.5 }     # feitiços com school = "gelo" causam metade do dano
experience = 80
gold = { min = 2, max = 8 }

[[creature.abilities]]
id = "mordida"
name = "Mordida"
damage = 30.0
range = 300.0
cooldown_secs = 5.0

[[creature.loot]]
item = "presa_de_lobo"
chance = 0.6
min = 1
max = 2
```

**Como a IA se comporta:** uma criatura hostil persegue o jogador atacável mais perto dentro de `aggro_radius`; se se
afastar mais que `leash_radius` de casa, volta e recupera a vida. Jogadores numa **zona segura** do mapa não são alvo.
Ela anda em linha reta (ainda não há linha de visão nem terreno no servidor). Com `[gameplay] simulate_creatures =
false`, nenhuma criatura se mexe.

### 4.4 NPCs e lojas (`[[npc]]`)

| Campo | Obrig. | Padrão | O que faz |
|---|---|---|---|
| `id`, `name`, `archetype` | sim | — | Como na criatura |
| `role` | não | `"ambient"` | `"ambient"`, `"merchant"`, `"quest_giver"`, `"trainer"` ou `"guard"`. Hoje só `merchant` muda algo (libera a loja) |
| `attitude` | não | `"friendly"` | Um NPC **nunca ataca**, mesmo `"hostile"` |
| `dialogue` | não | `[]` | Falas (cada uma até 500 bytes) |
| `shop` | não | `[]` | `{ item, price, stock }`. `stock` ausente = infinito. Só com `role = "merchant"` |
| `invulnerable` | não | `true` | `false` deixa o NPC ser atacado |
| `tags` | não | `[]` | Livre, sem uso hoje |

O jogador conversa com a tecla **F4** perto do NPC (a até ~5 m). A janela mostra as falas e a loja; as teclas **1–9**
compram uma unidade. O servidor confere distância, estoque, ouro e espaço no inventário. O estoque é por NPC e volta ao
original quando o servidor reinicia. Não existe vender itens ao NPC.

```toml
[[npc]]
id = "cacador_aldo"
name = "Caçador Aldo"
archetype = "BP_Student_C:ThaddeusTravers"   # Classe:Personagem
role = "merchant"
dialogue = [
  "Os lobos do vale andam ousados.",
  "Traga presas e eu faço um bom preço nas poções.",
]
shop = [
  { item = "pocao_wiggenweld", price = 100 },              # item de itens/exemplos.toml
  { item = "presa_de_lobo", price = 40, stock = 5 },      # só 5 até o servidor reiniciar
]
```

### 4.5 Itens (`[[item]]`)

| Campo | Obrig. | Padrão | O que faz |
|---|---|---|---|
| `id`, `name` | sim | — | `name` até 64 caracteres |
| `description` | não | `""` | Até 500 bytes (hoje não vai ao cliente) |
| `max_stack` | não | `99` | Máximo por pilha (1 a 9999) |
| `value` | não | `0` | Hoje sem uso |

Itens existem no **inventário do servidor** (até 64 itens diferentes por personagem), que o jogador vê na tecla **F3**.
Eles servem como saque, mercadoria, **chave de porta** ([5.3](#53-portas)) e moeda de troca para mods
(`giveItem`/`takeItem`). Ainda não dá para "usar" um item, nem colocá-lo no inventário nativo do jogo.

### 4.6 Feitiços (`[[spell]]`)

| Campo | Obrig. | Padrão | O que faz |
|---|---|---|---|
| `id`, `name` | sim | — | |
| `kind` | não | `"damage"` | `"damage"` ou `"heal"` (cura a si ou a outro jogador, nunca criaturas) |
| `school` | não | `"fisico"` | Escola livre. Casa com `resistances` das criaturas |
| `effect` | sim | — | Classe nativa do feitiço no jogo (o efeito visual e o lançamento) |
| `amount` | sim | — | Dano ou cura |
| `range` | sim | — | Alcance em cm (o servidor dá uma folga de 15% + 1,5 m) |
| `cooldown_secs` | não | `0` | Recarga (0 a 3600) |
| `level_required` | não | `1` | Nível mínimo. Acima de `max_level`, o registro avisa que ninguém poderá usar |

Classes de `effect` conferidas: `ConfringoSpellTool`, `IncendioSpellTool`, `DiffindoSpellTool`, `StupefySpellTool`,
`ExpelliarmusSpellTool`, `GlaciusSpellTool`, `DepulsoSpellTool`, `DescendoSpellTool`, `FlipendoSpellTool`,
`ReparoSpellTool`. Não use `EpiskeySpellTool`: o jogo não deixa o jogador lançá-lo.

Sem nenhum feitiço no conteúdo, o servidor avisa que os jogadores não conseguem lutar. Quando o jogador sobe de nível,
o cliente põe os feitiços novos na barra sozinho.

```toml
[[spell]]
id = "estilhaco_de_gelo"
name = "Estilhaço de Gelo"
kind = "damage"
school = "gelo"                  # o lobo acima resiste a 50% disso
effect = "GlaciusSpellTool"
amount = 45.0
range = 2000.0                   # 20 m
cooldown_secs = 3.0
level_required = 5
```

### 4.7 Spawns (`[[spawn]]`)

| Campo | Obrig. | Padrão | O que faz |
|---|---|---|---|
| `id` | sim | — | |
| `entity` | sim | — | Id de uma criatura ou NPC |
| `position` | sim | — | `[x, y, z]` em cm |
| `yaw` | não | `0` | Para onde olha, em graus |
| `count` | não | `1` | Quantas (1 a 50) |
| `radius` | não | `0` | Espalha as `count` num círculo |
| `respawn_secs` | não | o da criatura (60 para NPC) | Sobrescreve o tempo de renascer |
| `enabled` | não | `true` | `false` desliga sem apagar |

```toml
[[spawn]]
id = "matilha_do_vale"
entity = "lobo_cinzento"
position = [388500.0, -518500.0, -81900.0]   # arredores de Hogsmeade (troque pela sua posição)
count = 4
radius = 1000.0
respawn_secs = 240

[[spawn]]
id = "barraca_do_aldo"
entity = "cacador_aldo"
position = [388200.0, -518300.0, -81900.0]
yaw = 90.0
```

**Como achar uma posição:** no painel, aba **Mapa** → **Ao vivo** → **Pegar posição** de um jogador parado no lugar;
ou um comando de mod como o `/onde` da [seção 6.11](#611-exemplos-completos-passo-a-passo). X e Y são o plano; Z é a
altura.

> **Spawn em `content/` ou em `mapa/`?** O formato é o mesmo. Os de `content/` só mudam ao reiniciar; os de `mapa/`
> podem ser publicados ao vivo pelo editor e aceitam `count` até 100 ([5.8](#58-spawns-do-mapa-spawn)). Para
> criaturas que fazem parte do "lugar", prefira o mapa.

### 4.8 Como o conteúdo vira jogo

- **Saque:** cada linha de `loot` é sorteada com `chance × [rates] loot`; a quantidade, entre `min` e `max`; o ouro,
  entre `gold.min` e `gold.max` (× rate). O que não cabe no inventário se perde.
- **Dano:** `base × (1 − resistência da escola) × fator de nível`. Jogadores não têm resistência.
- **Morte da criatura:** o corpo fica 5 s; ela renasce em casa depois de `respawn_secs / [rates] spawn` (mínimo 6 s).

---

## 5. Mapa do servidor (`mapa/`)

O mapa é tudo o que você põe no mundo **além do terreno do jogo**: objetos, portas, baús, textos, teleportes, viagem
rápida, zonas, spawns, regras sobre o que é nativo do jogo e o ponto de nascimento. Referência completa:
[docs/map.md](docs/map.md). Exemplo que valida: [`config/mapa/exemplo.toml`](config/mapa/exemplo.toml) (com o
README da pasta).

> **Atenção:** o lado do cliente do mapa (protocolo v6) compila e tem testes, mas **ainda não foi validado no jogo
> real**. Teste no seu servidor antes de anunciar.

### 5.1 Pasta, camadas e o `mundo.toml` do editor

- A pasta é `map_dir` no `server.toml` (padrão `mapa`). Pasta ausente = mapa vazio.
- O servidor lê **todos** os `.toml` da pasta e subpastas, em ordem alfabética do caminho, e **soma** as listas. Cada
  arquivo é uma **camada**. Ex.: `mapa/hogsmeade.toml`, `mapa/arena.toml`, `mapa/eventos/natal.toml`.
- O mesmo `id` no mesmo tipo em dois arquivos é **erro** (`id repetido`): não existe "sobrescrever" por id.
- O **editor do painel grava só `mapa/mundo.toml`**. As outras camadas são suas, escritas à mão: o editor as mostra
  esmaecidas e só para leitura. O `mundo.toml` pode ser editado à mão com o servidor desligado.
- Quando a ordem importa: zonas com a mesma `priority` → vale a do arquivo que vem depois; regras nativas com o mesmo
  raio → vale a última; `[[player_spawn]]` padrão → o primeiro na ordem somada.
- **Mapa inválido impede o servidor de subir.** Os erros de validação dizem a entrada e o campo (não o arquivo); os de
  TOML dizem o arquivo.
- **Unidades:** posições em cm (`[x, y, z]`), rotações em graus (`[pitch, yaw, roll]`), tempos em segundos.
- **Limites:** 100.000 entradas no total, 512 pontos de viagem, 512 regras nativas, 5.000 criaturas de spawns do mapa
  (soma dos `count`), textos até 200 bytes, coordenadas até ±10.000.000 cm. Lugares onde o **jogador** vai parar
  (destino de teleporte, ponto de viagem, `respawn` de zona, nascimento) precisam ficar dentro de ±2.000.000 cm.

Tipos aceitos: `[[object]]`, `[[teleport]]`, `[[waypoint]]`, `[[zone]]`, `[[spawn]]`, `[[native]]` e
`[[player_spawn]]`.

### 5.2 Objetos (`[[object]]`): cenário, portas, baús e textos

| Campo | Padrão | O que faz |
|---|---|---|
| `id` | — (obrig.) | `a-z`, `0-9`, `_` |
| `type` | `"prop"` | `"prop"` (cenário), `"door"`, `"chest"` ou `"label"` (texto flutuante) |
| `name` | `""` | Nome (até 200 bytes) |
| `archetype` | — | Classe do jogo. Obrigatório, menos em `label` |
| `position` | — (obrig.) | `[x, y, z]` |
| `rotation` | `[0, 0, 0]` | `[pitch, yaw, roll]` |
| `scale` | `[1, 1, 1]` | Cada eixo de >0 a 100 |
| `collision` | `true` | `false` deixa atravessar |
| `enabled` | `true` | |
| `tags` | `[]` | Livre |
| `[object.door]`, `[object.chest]`, `[object.label]` | — | Detalhes do tipo (abaixo) |

```toml
[[object]]
id = "caixotes_da_praca"
type = "prop"
name = "Caixotes"
archetype = "BP_Crates_B_C"
position = [357600.0, -455600.0, -78069.0]
rotation = [0.0, 45.0, 0.0]   # [pitch, yaw, roll] em graus

[[object]]
id = "placa_da_praca"
type = "label"
name = "Placa"
position = [357102.0, -455700.0, -77900.0]
collision = false
[object.label]
text = "Bem-vindo! Arena de duelos a leste."
color = [255, 220, 150, 255]   # RGBA
```

O cliente cria o ator pela classe. Se a classe não existir no jogo, ele grava um aviso no registro e mostra um
marcador de texto no lugar. Para escolher classes de objetos, use a importação do jogo ([5.11](#511-editor-do-painel-aba-mapa))
ou o console de desenvolvimento ([9.4](#94-console-de-desenvolvimento-do-mod)).

### 5.3 Portas

`[object.door]`: `open` (`false`), `locked` (`false`), `key_item` (item de `content/`), `level_required` (`0`) e
`auto_close_secs` (`0` = fica aberta).

- O jogador usa a porta com **F4**, a até 4 m. Quem está perto pode **fechar** uma porta aberta.
- Fechada e destrancada: abre se o nível bastar.
- **Trancada** com `key_item`: abre se o jogador tiver o item (que não é gasto) e o nível. Sem chave, mas com
  `level_required`: basta o nível. Sem chave nem nível: só um **mod** abre (`arcantia.map.setDoor`).
- Abrir **não destranca**: ao fechar (por alguém ou pelo `auto_close_secs`), a porta volta trancada.
- O estado é o mesmo para todos, fica em memória e volta ao do arquivo ao reiniciar.

```toml
[[object]]
id = "porta_do_deposito"
type = "door"
name = "Porta do depósito"
archetype = "BP_Door_Template_C"
position = [356500.0, -456400.0, -78069.0]
rotation = [0.0, 90.0, 0.0]
[object.door]
locked = true                  # só abre com a chave, o nível ou um mod
key_item = "osso_de_troll"     # item de content/ (continua no inventário)
auto_close_secs = 30           # fecha (e tranca de novo) sozinha depois de 30 s
```

### 5.4 Baús

`[object.chest]`: `loot` (mesmo formato do saque de criatura), `gold` (`{ min, max }`), `respawn_secs` (`600`; `0` =
nunca enche de novo), `shared` (`false`) e `level_required` (`0`).

- `shared = false`: **cada conta** saqueia uma vez e o baú enche de novo para ela depois de `respawn_secs`.
- `shared = true`: o primeiro leva tudo; o baú fica vazio para todos até encher.
- O saque usa `[rates] loot` e entra no inventário do servidor. Quem já saqueou fica só em memória: reiniciar enche
  todos os baús. No cliente, o baú nativo não anima ao abrir (só muda a dica do HUD).

```toml
[[object]]
id = "bau_do_viajante"
type = "chest"
name = "Baú do viajante"
archetype = "BP_M_TreasureChest_C"
position = [357900.0, -456300.0, -78069.0]
[object.chest]
loot = [
  { item = "pocao_wiggenweld", chance = 1.0, min = 1, max = 2 },
  { item = "seda_de_aranha", chance = 0.3, min = 1, max = 1 },
]
gold = { min = 10, max = 25 }
respawn_secs = 900     # cada conta saqueia de novo depois de 15 min
shared = false
```

### 5.5 Navegação e teleportes: origem → alcance → destino

Todo sistema que leva o jogador de um lugar a outro tem as mesmas três partes, e o editor do painel usa os mesmos
nomes (grupos **Origem**, **Alcance** e **Destino** no Inspetor do teleporte e da viagem rápida; na zona, o campo
**Renascer (destino)**):

- **Origem**: o lugar de onde o teleporte é (onde o jogador precisa estar, ou onde fica o marcador).
- **Alcance**: a distância da origem que conta (o raio que dispara, descobre ou deixa usar). Quando não há, a tabela
  diz "—".
- **Destino**: a posição (e a direção, `yaw`) para onde o jogador é levado.

Vale também para o que você criar: um mod ou um campo novo que leve o jogador a algum lugar precisa dizer qual é a
origem, qual é o alcance (ou que não há) e qual é o destino.

#### Todos os teleportes do jogo

| Sistema | Origem (de onde é) | Alcance | Destino (para onde vai) | Quando acontece | O jogador vê | Mods recebem `teleported`? |
|---|---|---|---|---|---|---|
| Teleporte (`[[teleport]]`, abaixo) | `position` | `radius` (esfera, em 3D) | `destination` + `destination_yaw` | ao **entrar** no alcance, sem tecla (com o nível e fora da recarga) | o `name` ("Teleporte" se vazio) | sim |
| Viagem rápida (`[[waypoint]]`, [5.6](#56-viagem-rápida-waypoint)) | `position` (o marcador) | `discover_radius` (no plano): chegar perto **descobre** o ponto; a viagem sai de qualquer lugar | `arrival` + `arrival_yaw`; sem eles, o próprio marcador (`position` + `yaw`) | pelo menu **F8**, para um ponto já descoberto, vivo e fora de combate | "Viagem rápida: <nome>" | sim |
| Renascer ([5.7](#57-zonas-zone) e [3.2](#32-gameplay-combate-progressão-e-vida)) | a zona onde o jogador caiu (a de maior prioridade) | `radius` (círculo) ou `size` (caixa) da zona | 1. `respawn` da zona (o `yaw` é o que o jogador tinha); 2. o `[[player_spawn]]` padrão (com o `yaw` dele); 3. `[gameplay] respawn_point`; 4. onde caiu | ao reaparecer depois de derrotado | "Você reapareceu" | **não** (use `playerDied`) |
| Nascimento (`[[player_spawn]]`, [5.9](#59-nascimento-player_spawn)) | — | — | `position` + `yaw` do ponto padrão | personagem **novo** (sem posição salva), ao entrar | — | não |
| Painel (aba Mapa → Ao vivo → **Teleportar ▾**, ou clique direito → **Teleportar jogador para cá**) | onde o jogador está | — | o centro da vista ou o ponto clicado (com a altura atual do jogador), a **origem** da entrada selecionada ou o **destino** dela | na hora | "editor do mapa" | sim |
| Mod (`player.teleport`, `arcantia.map.teleport`, permissão `map`) | onde o jogador está (`player.position`) | — (o servidor não confere; o mod pode conferir o seu, [exemplo abaixo](#teleporte-por-mod-um-portal-por-comando)) | o `x, y, z` e o `yaw` que o mod passa | na hora | "Teleporte do servidor" | sim |

O servidor **recusa o mapa** (ao iniciar ou ao publicar; o painel mostra em **Problemas**) quando um destino:

- fica fora de ±2.000.000 cm em qualquer eixo (lá o jogador não pode estar);
- ficou em `[0, 0, 0]` (`destination`, `arrival` ou `respawn`): é o que um campo esquecido teria, e nada do mapa do
  jogo fica exatamente na origem;
- de um **teleporte** fica dentro do próprio alcance (a menos de `radius` da `position`): o jogador chegaria em cima
  do teleporte e ficaria parado nele. A mensagem diz a distância e o raio, por exemplo
  `teleporte "x": destination fica dentro do próprio raio de entrada (1.2 m da origem, raio 1.5 m)`.

Destinos do painel e dos mods são conferidos na hora: fora de ±2.000.000 cm, o mod recebe um erro ("posição fora dos
limites do mundo") e o pedido do painel é ignorado (aviso no registro do servidor).

**O que acontece no jogo**, em qualquer um dos sistemas:

1. O **servidor** decide (o cliente nunca escolhe o destino): muda na hora a posição que ele conhece do jogador para o
   destino, com o giro de chegada, e manda a mensagem `Teleported` com o motivo ("Para Hogsmeade",
   "Viagem rápida: Hogsmeade", "editor do mapa", "Teleporte do servidor"...). No renascer, a mensagem é
   `Respawned`.
2. O mod obedece, põe o personagem no destino e mostra o motivo.
3. Durante até 5 s, estados antigos que ainda chegam do cliente (de antes do teleporte) são ignorados: ninguém é
   "puxado de volta" nem expulso por isso. Se o jogo não conseguir levar o personagem, o servidor volta a aceitar
   a posição dele depois desses 5 s.
4. Mods recebem o evento `teleported(player, position, yaw, reason)` (com `position`/`yaw` = o destino) em todos os
   casos, **menos** no renascer.
5. Depois de qualquer teleporte, o jogador fica "desarmado" até sair de todas as áreas de `[[teleport]]`: levar
   alguém à origem de um teleporte (pelo painel ou por um mod) não o dispara.

#### Teleporte (`[[teleport]]`)

Uma área (esfera) que leva o jogador a outro lugar **ao entrar**, sem tecla.

| Parte | Campo | Padrão | O que faz |
|---|---|---|---|
| | `id` | — (obrig.) | |
| | `name` | `""` | Aparece no aviso ("Teleporte" se vazio) |
| **Origem** | `position` | — (obrig.) | Centro da área |
| | `archetype` | — | Classe de um marcador visível na origem (opcional) |
| **Alcance** | `radius` | `150` | Raio da esfera que dispara |
| **Destino** | `destination` | — (obrig.) | Para onde o jogador vai (fora do `radius`, não `[0, 0, 0]`) |
| | `destination_yaw` | `0` | Para onde ele olha ao chegar |
| Regras | `level_required` | `0` | Nível mínimo ("Este teleporte exige o nível N.") |
| | `cooldown_secs` | `3` | Recarga por jogador e por teleporte |
| | `enabled` | `true` | |

Depois de qualquer teleporte (e ao entrar no servidor), o jogador precisa **sair** de todas as áreas antes de disparar
outra: assim, dois teleportes de ida e volta não viram um laço. Mesmo assim, ponha o destino **fora** do raio de
qualquer teleporte, para o jogador não chegar "em cima" de outro. Com áreas sobrepostas, vale a de centro mais perto.

```toml
# Ida e volta entre a praça e Hogsmeade.
[[teleport]]
id = "praca_para_hogsmeade"
name = "Para Hogsmeade"
position = [357102.0, -456700.0, -78069.0]       # origem: centro da área
radius = 150.0                                    # alcance: 1,5 m
destination = [385297.0, -521400.0, -81896.0]    # destino (4 m do teleporte de volta, fora do raio dele)
destination_yaw = 180.0                           # chega olhando para 180°
cooldown_secs = 5

[[teleport]]
id = "hogsmeade_para_praca"
name = "Para a Praça do Encontro"
position = [385700.0, -521400.0, -81896.0]       # origem: centro da área, em Hogsmeade
radius = 150.0                                    # alcance: 1,5 m
destination = [357102.0, -456200.0, -78069.0]    # destino: na praça, 5 m do teleporte de ida
destination_yaw = 90.0                            # chega olhando para o centro da praça (+Y)
cooldown_secs = 5
```

**No jogo:** o jogador pisa a menos de 1,5 m da origem, o servidor percebe (ele confere ~10 vezes por segundo) e o
leva ao destino, com o aviso "Para Hogsmeade". Para usar de novo, precisa sair da área e esperar o `cooldown_secs`.

#### Teleporte por mod: um portal por comando

Um mod não tem campos `position`/`radius`/`destination`: no teleporte de um mod, a **origem** é sempre onde o jogador
está (`player.position`), o servidor **não confere alcance** e o **destino** é a coordenada que o mod passa. Se você
quer um alcance ("só funciona perto da pedra"), o próprio mod confere a distância antes de teleportar. Este mod põe as
três partes no `[config]`, para o dono mudar sem mexer no código:

```toml
# mods/portal/mod.toml
id = "portal"
name = "Portal por comando"
version = "1.0.0"
api = 1
permissions = ["commands", "chat", "map"]

[config]
origem = [357102.0, -456700.0, -78069.0]   # origem: onde o portal fica
alcance_cm = 500                           # alcance: a até 5 m da origem (0 = de qualquer lugar)
destino = [385297.0, -521400.0, -81896.0]  # destino: para onde o jogador vai
destino_yaw = 180.0                        # e para onde fica virado
```

```js
// mods/portal/server/main.js
const { origem, alcance_cm, destino, destino_yaw } = arcantia.config;

arcantia.command("portal", { help: "leva a Hogsmeade, perto do portal da praça" }, (player) => {
  const aqui = player.position; // a origem do teleporte de um mod: onde o jogador está agora
  if (!player.alive || !aqui) {
    player.sendMessage("Agora não dá para usar o portal.");
    return;
  }
  // O servidor não confere alcance no teleporte de mod: quem confere é o mod.
  const dist = Math.hypot(aqui.x - origem[0], aqui.y - origem[1], aqui.z - origem[2]);
  if (alcance_cm > 0 && dist > alcance_cm) {
    player.sendMessage(`Chegue mais perto do portal (faltam ${Math.ceil((dist - alcance_cm) / 100)} m).`);
    return;
  }
  player.teleport(destino[0], destino[1], destino[2], destino_yaw);
});
```

**No jogo:** perto da pedra, `/portal` leva o jogador a Hogsmeade com o aviso "Teleporte do servidor"; longe, ele lê
"Chegue mais perto do portal (faltam 12 m).". A posição que o mod lê é a que o **servidor** conhece (atualizada a cada
estado que o cliente manda), não a da tela. Sem a permissão `map`, `player.teleport` lança um erro que diz qual falta.
Mais sobre mods na [seção 6](#6-mods-do-servidor-javascript).

### 5.6 Viagem rápida (`[[waypoint]]`)

| Parte | Campo | Padrão | O que faz |
|---|---|---|---|
| | `id`, `name` | — (obrig.) | `name` aparece no menu e não pode ser vazio |
| **Origem** | `position` | — (obrig.) | Onde fica o marcador (o que o jogador encontra e descobre) |
| | `yaw` | `0` | Giro do marcador (e da chegada, sem `arrival_yaw`) |
| | `archetype` | — | Classe do marcador visível (opcional) |
| **Alcance** | `discover_radius` | `800` | Chegar a essa distância (no plano; a altura não conta) descobre o ponto. Também é o alcance da tecla F4 no marcador (no mínimo 4 m) |
| **Destino** | `arrival` | — | Onde o jogador chega ao viajar. Sem ele, chega no próprio marcador (`position`) |
| | `arrival_yaw` | — | Para onde ele olha ao chegar. Sem ele, vale o `yaw` |
| Regras | `unlocked` | `false` | `true` = já vem descoberto para todos |
| | `enabled` | `true` | |

- Use `arrival` para o jogador **não** aparecer dentro do objeto que marca o ponto, numa parede ou no meio de uma
  escada. Mapas antigos, sem `arrival`, continuam iguais.
- Descobrir grava no banco (para sempre, por conta) e mostra "Ponto de viagem descoberto: <nome>". Só o marcador
  descobre: passar pela chegada não descobre nada.
- O jogador abre o menu com **F8** (de qualquer lugar), escolhe com ↑/↓ ou 1–9 e confirma com Enter. O servidor
  recusa se ele estiver derrotado, em combate (5 s), ou se o ponto não existir ou não estiver descoberto. Aceito, o
  jogador vai para o **destino** ("Viagem rápida: <nome>").
- Não há "alcance para usar": a viagem sai de qualquer lugar, e usar o marcador com F4 só descobre o ponto.
- A viagem rápida **nativa** do jogo é outra coisa: são as travas `FT_*` de `[gameplay] game_unlocks`.

```toml
# Sem arrival: chega no próprio marcador.
[[waypoint]]
id = "praca_do_encontro"
name = "Praça do Encontro"
position = [357102.0, -455967.0, -78069.0]   # origem e destino (sem arrival), virado para o yaw (0)
unlocked = true                              # alcance não importa: já aparece no menu de todos

# Com arrival: chega ao lado do marcador, não dentro dele.
[[waypoint]]
id = "hogsmeade"
name = "Hogsmeade"
position = [385297.0, -521900.0, -81896.0]   # origem: o braseiro que marca o ponto
yaw = 180.0
discover_radius = 1500.0                     # alcance: descobre a 15 m
arrival = [385297.0, -521600.0, -81896.0]    # destino: 3 m do braseiro (em +Y), fora dele
arrival_yaw = 90.0                           # virado para +Y: de costas para o braseiro
archetype = "BP_FastTravel_Brazier_C"
```

O renascer da zona segue o mesmo modelo (origem e alcance = a própria zona, destino = `respawn`); exemplo em
[5.7](#57-zonas-zone).

#### Passo a passo no editor (teleporte e viagem rápida)

1. Aba **Mapa** → **Criar ▾** → **Teleporte** (ou **Viagem rápida**), ou clique direito no mapa → **Criar aqui**.
2. No canvas, cada entrada mostra as três partes: o **círculo** em volta é o alcance, a **seta tracejada** vai da
   origem ao destino e o **losango** na ponta é o destino (o risquinho nele mostra para onde o jogador vai olhar).
   - Arraste a entrada para mover a **origem**; a alça quadrada no círculo muda o **alcance**.
   - Arraste o losango dourado para mover o **destino**; a bolinha perto dele gira a chegada.
   - Viagem rápida sem destino próprio chega no marcador: o losango dourado aparece ao lado dele, escrito
     "destino = marcador (arraste)". Arrastá-lo **cria** o destino (`arrival`).
3. No **Inspetor**, os campos vêm em três grupos rotulados **Origem**, **Alcance** e **Destino**. Na viagem rápida, a
   caixa "destino próprio" liga ou desliga o `arrival` (desligada = chega no marcador).
4. Para usar um lugar exato do jogo, peça a alguém (ou vá você) até lá e use, no Inspetor,
   **📍 origem = posição do jogador** ou **📍 destino = posição do jogador** (escolha o jogador na lista; o destino
   leva também a direção para onde ele está olhando). Na aba **Ao vivo**, **Pegar posição** põe a posição na
   origem e **Pegar destino** no destino da entrada selecionada.
5. **Problemas** mostra na hora um destino dentro do próprio raio, em `[0, 0, 0]` ou fora do mundo; clique na
   mensagem para selecionar a entrada.
6. **Publicar** e teste: em **Ao vivo → Teleportar ▾**, "para o destino da entrada selecionada" leva um jogador direto
   ao destino para conferir se ele não cai dentro de uma parede.
7. Ctrl+Z desfaz qualquer passo (inclusive criar o destino arrastando o losango).

### 5.7 Zonas (`[[zone]]`)

Uma zona não tem "tipo": ela combina três regras independentes, `pvp`, `safe` e `respawn`.

| Campo | Padrão | O que faz |
|---|---|---|
| `id`, `name`, `center` | — (obrig.) | |
| `shape` | `"circle"` | `"circle"` (usa `radius`, padrão 2000) ou `"box"` (usa `size = [largura, profundidade]`, padrão `[4000, 4000]`, girado por `yaw`) |
| `pvp` | o do servidor | `"no_pvp"`, `"pvp"` ou `"pvp_enforced"` dentro da zona |
| `safe` | `false` | Ninguém sofre dano aqui dentro, nem de criaturas; criaturas ignoram quem está aqui |
| `respawn` | — | **Destino** do renascer: quem cai aqui dentro reaparece neste ponto (a origem e o alcance são a própria zona; sem `respawn`, vale o nascimento padrão) |
| `announce` | `true` | Mostra "Você entrou em <nome>. Área segura." / "PvP liberado." / "Sem PvP." |
| `priority` | `0` | Zonas sobrepostas: vale a de maior prioridade |
| `enabled` | `true` | |

As zonas valem no plano (a altura não conta). Entre dois jogadores em zonas diferentes, vale a regra **mais
restritiva** das duas (`no_pvp` < `pvp` < `pvp_enforced`).

```toml
[[zone]]
id = "praca_segura"
name = "Praça do Encontro"
shape = "circle"
center = [357102.0, -455967.0, -78069.0]     # origem do renascer: a zona
radius = 2500.0                              # alcance: 25 m em volta do centro
safe = true
respawn = [357102.0, -455967.0, -78069.0]    # destino: quem cai aqui reaparece no centro

[[zone]]
id = "arena_de_duelos"
name = "Arena de Duelos"
shape = "box"
center = [361000.0, -455967.0, -78069.0]
size = [3000.0, 2000.0]
yaw = 30.0
pvp = "pvp"
priority = 1
```

### 5.8 Spawns do mapa (`[[spawn]]`)

O mesmo formato de [4.7](#47-spawns-spawn), com três diferenças: `count` vai até 100 (5.000 no total), o `id` não pode
repetir um spawn de `content/`, e **publicar o mapa** aplica ao vivo (spawn novo entra; alterado ou removido sai; sem
mudança, as criaturas continuam onde estão). A `entity` precisa existir em `content/`. Mods não removem essas
criaturas.

```toml
[[spawn]]
id = "guarda_da_praca"
entity = "guarda_da_ponte"     # NPC de content/npcs/exemplos.toml
position = [357400.0, -456000.0, -78069.0]
yaw = 180.0
```

### 5.9 Nascimento (`[[player_spawn]]`)

Onde nasce um personagem **novo** (sem posição salva): o primeiro com `default = true`; se nenhum estiver marcado,
**o primeiro da lista**. Sem nenhum, quem decide é o jogo. Também entra na ordem de renascimento
([3.2](#32-gameplay-combate-progressão-e-vida)). No modelo de [5.5](#55-navegação-e-teleportes-origem--alcance--destino)
ele só tem **destino** (`position` + `yaw`): não há origem nem alcance, vale para o mundo todo.

```toml
[[player_spawn]]
id = "patio_inicial"
name = "Pátio inicial"
position = [357102.0, -455967.0, -78069.0]   # destino: onde o personagem aparece
yaw = 90.0                                   # e para onde fica virado
default = true
```

### 5.10 O que é nativo do jogo (`[[native]]`)

O cliente já esconde a população do modo história (os NPCs do jogo), porque o seu servidor é quem decide quem existe
no mundo. As regras `[[native]]` dizem o que fazer com **atores do próprio jogo**, por classe:

| Campo | Padrão | O que faz |
|---|---|---|
| `class` | — (obrig.) | Classe do jogo; aceita `*` (ex.: `BP_HW_*Armor_C`) |
| `center` | `[0, 0, 0]` | Centro |
| `radius` | `0` | `0` = o mapa todo; com raio, só perto de `center` |
| `action` | `"keep"` | `"keep"` (fica), `"hide"` (some: invisível e sem colisão) ou `"passable"` (visível, sem colisão) |
| `note` | `""` | Anotação sua; não vai ao cliente |

Quando várias regras casam, vale a de **menor raio** (a mais local); empate, a última. O cliente **nunca destrói**
um ator nativo: ele só esconde ou tira a colisão.

```toml
[[native]]
class = "BP_HW_RavenclawArmor_C"
center = [357102.0, -455967.0, -78069.0]
radius = 3000.0
action = "keep"
note = "armaduras da praça ficam"
```

### 5.11 Editor do painel (aba **Mapa**)

Documentação completa: [docs/painel.md](docs/painel.md#mapa).

1. Abra o painel (`arcantia-host.exe`) → aba **Mapa**. Você vê o mapa somado (suas camadas esmaecidas + `mundo.toml`),
   visto de cima, em metros.
2. **Criar ▾** (ou clique direito → **Criar aqui**) cria qualquer tipo, com id livre.
3. O **Inspetor** tem todos os campos. As listas usam os itens, criaturas e NPCs do seu `content/`. No teleporte e na
   viagem rápida, os campos vêm nos grupos **Origem**, **Alcance** e **Destino**
   ([5.5](#55-navegação-e-teleportes-origem--alcance--destino)), com os botões **📍 origem = posição do jogador** e
   **📍 destino = posição do jogador** (o destino leva também o giro do jogador); na zona, **Renascer (destino)** tem o
   mesmo botão de destino. Alças no canvas ajustam giro, raio (alcance), canto da caixa, destino do teleporte e da
   viagem rápida (losango dourado + bolinha do giro na chegada; arrastar muda só X/Y, a altura fica) e ponto de
   renascer.
4. **Problemas** valida ao vivo, com as mesmas regras do servidor (destino em `[0, 0, 0]`, dentro do próprio raio ou
   fora do mundo aparece aqui).
5. **💾 Salvar** (Ctrl+S) grava `mapa/mundo.toml` (vale no próximo início).
6. **Publicar** aplica no servidor **no ar**, sem reiniciar: quem está online recebe a mudança. **Salvar e publicar**
   faz os dois. Publicar sem salvar vale até reiniciar.
7. **Ao vivo**: jogadores e criaturas a ~2 Hz; por jogador, **Centralizar**, **Seguir**, **Pegar posição** (na
   entrada selecionada; no teleporte e na viagem rápida, na origem), **Pegar destino** (no destino do teleporte, na chegada da viagem rápida ou no
   renascer da zona), **Pegar Z**, **Criar aqui** e **Teleportar ▾** ("para o centro da vista", "para a entrada
   selecionada" e **"para o destino da entrada selecionada"**, para conferir onde o jogador chega). O clique direito
   no mapa também tem **Teleportar jogador para cá**.
8. **Importar do jogo**: com alguém no jogo, escolha o jogador e o raio; o mod dele lista os objetos nativos em volta
   (até 60 s). Você converte a seleção em cenário, porta, baú, ponto de viagem, teleporte ou regra nativa; "esconder o
   original do jogo" cria também uma regra `hide` de 1 m.
9. **Fundo**: uma imagem local (PNG/JPG) calibrada por dois pontos, para desenhar por cima.

Atalhos: Ctrl+Z/Ctrl+Y desfazem e refazem, Ctrl+D duplica, Ctrl+C/X/V copiam o TOML, Del apaga, setas movem
(Shift ×10), G liga o encaixe, F enquadra a seleção, Home enquadra tudo.

**Fluxo sugerido:** importe os objetos de um lugar → converta → ajuste → **Publicar** → peça a alguém que confira no
jogo → **Salvar**. Para conteúdo que você quer versionar ou compartilhar, mova as entradas prontas do `mundo.toml` para
uma camada própria (`mapa/minha-vila.toml`) com o servidor parado.

---

## 6. Mods do servidor (JavaScript)

Referência: [docs/mods.md](docs/mods.md). Exemplos: [`config/mods`](config/mods) (`boas-vindas` no formato próprio e
`exemplo-compativel` no formato `package.json`).

Os mods rodam **no servidor**, numa thread própria, com o motor QuickJS. Os jogadores não baixam nada; eles só veem o
resultado (mensagens, itens, criaturas, hora, clima, portas, teleportes).

### 6.1 Estrutura de um mod

```
mods/
  meu-mod/
    mod.toml
    server/main.js
    server/util.js        (opcional, carregado com require)
    dados.json            (opcional, carregado com require)
```

`mod.toml`:

| Campo | Obrig. | O que é |
|---|---|---|
| `id` | sim | Igual ao **nome da pasta**. Começa com `a-z` ou `0-9`; depois `a-z`, `0-9`, `-`, `_`; até 64 |
| `name` | sim | Nome exibido |
| `version` | sim | Texto livre |
| `author`, `description` | não | |
| `api` | sim | Precisa ser `1` |
| `main` | não | Lista de scripts, executados em ordem. Padrão `["server/main.js"]`. Só `.js` ou `.cjs` (TypeScript: compile antes) |
| `dependencies` | não | Ids de mods que precisam carregar antes ([6.10](#610-mods-de-mods-mods-que-usam-outros-mods)) |
| `permissions` | não | O que o mod pode fazer ([6.4](#64-permissões)) |
| `[config]` | não | Tabela livre; chega ao script como `arcantia.config` (só leitura) |

Campo desconhecido no `mod.toml` é erro. Na carga, o servidor lê para a memória os `.js`, `.cjs` e `.json` da pasta
(até 1000 arquivos e 8 MB; ignora `node_modules` e nomes que começam com `.`). Depois disso o mod não lê mais o disco.

Dentro do mod, `require("./util")` carrega outro arquivo do **próprio** mod (tenta `""`, `.js`, `.cjs`, `.json` e
`/index.js`). Não existem `import`, `require("fs")`, pacotes npm nem caminhos fora da pasta.

### 6.2 Instalar, ligar, desligar e limitar

1. Copie a pasta para `mods/` (ao lado do `server.toml`).
2. Painel → aba **Mods** → **Recarregar todos** (ou reinicie o servidor).
3. Confira as permissões no cartão do mod.

`[mods]` no `server.toml`:

| Opção | Padrão | O que faz |
|---|---|---|
| `enabled` | `true` | Carrega os mods |
| `dir` | `"mods"` | Pasta, uma subpasta por mod |
| `disabled` | `[]` | Mods desligados, pelo id (a caixa da aba Mods grava aqui e vale na hora) |
| `compat` | `false` | Também lê recursos `package.json` ([6.12](#612-formato-compatível-packagejson)) |
| `time_limit_ms` | `50` | Tempo máximo de um mod por evento (5 a 1000; carregar: 10 vezes isso) |
| `memory_mb` | `32` | Memória de cada mod (8 a 1024) |
| `max_errors` | `10` | Eventos seguidos com erro até o mod ser **suspenso** |
| `command_prefix` | `"/"` | O que marca um comando no chat (1 a 3 símbolos) |
| `admins` | `[]` | Contas tratadas como administrador nos comandos dos mods |
| `[mods.permissions]` | vazio | **Teto** de permissões por mod: `boas-vindas = ["chat"]` |

Estados na aba Mods: **rodando**, **pronto** (servidor parado), **desligado**, **com erro** (não carregou: manifesto,
sintaxe ou dependência) e **suspenso** (errou `max_errors` eventos seguidos; **Recarregar** tenta de novo). Um mod com
erro não derruba o servidor nem os outros. Erros e `arcantia.log` vão para `data/logs`, com o id do mod.

### 6.3 Ciclo de vida

1. **Carga**, quando o servidor sobe (antes de aceitar jogadores) ou ao recarregar: os scripts de `main` rodam do topo
   ao fim. É aqui que você registra ouvintes, comandos e exports. Se o mod tem `storage`, os dados dele já estão
   disponíveis.
2. **Eventos**: cada evento roda em todos os mods, na ordem de carga, um de cada vez. O mundo **nunca espera** um mod:
   se a fila (4096 eventos) encher, eventos são descartados e a aba Mods mostra "eventos perdidos".
3. **Parada** (desligar, recarregar ou servidor encerrando): o evento `modStop` roda; depois saem os ouvintes, os
   comandos, os timers e as criaturas que o mod criou. Recarregar um mod para também os que dependem dele, e recarrega
   todos. Um mod suspenso **não** recebe `modStop`.

`arcantia.storage` sobrevive a recargas e reinícios. Variáveis comuns do script, não.

### 6.4 Permissões

Ler é livre. Mudar algo exige a permissão declarada em `permissions`.

| Permissão | Libera |
|---|---|
| `chat` | `player.sendMessage`, `arcantia.world.broadcast` |
| `chat.filter` | Cancelar ou trocar mensagens do chat; cancelar comandos (evento `command`) |
| `commands` | `arcantia.command` |
| `world` | `arcantia.world.setTime`, `arcantia.world.setWeather` |
| `items` | `player.giveItem`, `player.takeItem`, `player.addGold` |
| `npcs` | `arcantia.world.spawnEntity`, `arcantia.world.removeEntity`, `entity.remove()` (remover: só as criaturas do próprio mod) |
| `players.kick` | `player.kick` |
| `storage` | `arcantia.storage.*` |
| `map` | `arcantia.map.teleport`, `player.teleport`, `arcantia.map.setDoor` |

Como o dono controla:

- Sem entrada em `[mods.permissions]`, o mod tem tudo o que declara.
- Com entrada, vale só o que está **nos dois** (o declarado e o da lista do dono).
- Chamar sem permissão lança um erro claro: `falta a permissão "items": acrescente-a em permissions, no mod.toml de
  "meu-mod"` ou `o dono do servidor não liberou "items" para "meu-mod" ([mods.permissions] no server.toml)`.

### 6.5 Eventos

Assine com `arcantia.on(nome, fn)`, `arcantia.once(nome, fn)` e cancele com `arcantia.off(nome, fn)`. Nome desconhecido lança
erro com a lista dos que existem.

| Evento | Argumentos | Observações |
|---|---|---|
| `playerJoin` | `(player)` | |
| `playerLeave` | `(player)` | |
| `chat` | `(player, text)` | Devolver `false` cancela; devolver um texto troca a mensagem. As duas coisas exigem `chat.filter`. O chat espera os mods até 0,5 s; depois passa sem filtro |
| `command` | `(player, name, args, raw)` | Antes de qualquer comando. Devolver `false` cancela (exige `chat.filter`) |
| `playerDied` | `(player, killer)` | `killer`: `{ kind: "player", player }`, `{ kind: "entity", entity }` ou `null` |
| `entityDied` | `(entity, killer)` | `killer`: um `Player` ou `null` |
| `levelUp` | `(player, level, previous)` | |
| `doorChanged` | `(object, state, player)` | `state`: `"open"`, `"closed"` ou `"locked"`; `player` é `null` se a porta fechou sozinha ou foi um mod |
| `chestOpened` | `(player, object, loot)` | `loot = { items: [{ item, quantity }], gold }` (o que entrou no inventário) |
| `teleported` | `(player, position, yaw, reason)` | O servidor mudou o jogador de lugar (teleporte do mapa, viagem rápida, painel, mod); `position`/`yaw` = o destino. **Não** dispara no renascer |
| `zoneEntered` | `(player, zone)` | `zone = { id, name, pvp, safe }` |
| `zoneLeft` | `(player, zone)` | |
| `waypointDiscovered` | `(player, waypoint)` | `waypoint = { id, name }` |
| `tickMinute` | `(time)` | A cada 60 s reais; `time` igual a `arcantia.world.time` |
| `modStop` | `()` | O mod vai parar |
| `"<id>:<nome>"` | o que o outro mod mandou | Eventos de outros mods ([6.10](#610-mods-de-mods-mods-que-usam-outros-mods)) |

Exemplo de filtro de chat (permissões `chat.filter`):

```js
const proibidas = ["palavrao1", "palavrao2"];
arcantia.on("chat", (player, text) => {
  let limpo = text;
  for (const p of proibidas) limpo = limpo.replaceAll(p, "***");
  if (limpo !== text) return limpo;   // troca a mensagem
});
```

### 6.6 A API `arcantia`, por grupo

**Identidade:** `arcantia.id`, `arcantia.version`, `arcantia.config` (do `mod.toml`).

**Jogadores** (ler é livre):

| Chamada | Devolve |
|---|---|
| `arcantia.players.list()` | `Player[]` dos online |
| `arcantia.players.get(id ou player)` | `Player` ou `null` |
| `arcantia.players.find(apelido)` | `Player` ou `null` (sem diferenciar maiúsculas) |

**`Player`:**

- Fixos: `id` (vale **enquanto** ele está conectado), `accountId` (a conta: **use este para guardar dados**),
  `nickname`, `house` (`"Gryffindor"`, `"Hufflepuff"`, `"Ravenclaw"`, `"Slytherin"` ou `"Unknown"`), `gender`,
  `role` (`"player"`, `"moderator"` ou `"admin"`).
- Atualizados sozinhos: `online`, `level`, `experience`, `health`, `maxHealth`, `alive`, `gold`, `position`
  (`{ x, y, z }` em cm, ou `null`).
- Métodos:

| Método | Permissão | Devolve |
|---|---|---|
| `inventory()` | — | `{ gold, items: [{ item, quantity }] }` ou `null` |
| `sendMessage(texto)` | `chat` | `true`/`false`. Até 12 linhas; aparece como aviso do servidor |
| `giveItem(item, qtd = 1, motivo = "")` | `items` | Quantos couberam. O item precisa existir em `content/` |
| `takeItem(item, qtd = 1)` | `items` | `true`/`false` (tudo ou nada) |
| `addGold(quantia, motivo = "")` | `items` | `true`/`false` (negativo tira; `false` se não houver o bastante) |
| `teleport(x, y, z, yaw = 0)` | `map` | `true`/`false` |
| `kick(motivo = "")` | `players.kick` | `true` se estava online |

**Mundo:**

| Chamada | Permissão | O que faz |
|---|---|---|
| `arcantia.world.time` | — | `{ hour, minute, second, weather, dayLengthSecs, players }` |
| `arcantia.world.setTime(hora, minuto = 0)` | `world` | Muda a hora do jogo para todos |
| `arcantia.world.setWeather(clima)` | `world` | `"clear"`, `"cloudy"`, `"rain"`, `"storm"`, `"fog"` ou `"snow"` |
| `arcantia.world.broadcast(texto)` | `chat` | Aviso a todos; devolve quantos receberam |
| `arcantia.world.spawnEntity(def, {x, y, z}, { yaw, respawn })` | `npcs` | Cria uma criatura ou NPC de `content/`. Devolve `Entity`. Até 500 somando todos os mods |
| `arcantia.world.entity(id)` | — | `Entity` ou `null` |
| `arcantia.world.removeEntity(id)` | `npcs` | Remove uma criatura criada pelo **próprio** mod (de outro mod dá erro: peça a ele uma função exposta com `arcantia.exports`) |

**`Entity`:** `id`, `def`, `kind` (`"creature"` ou `"npc"`), `name`, `level`, `exists`, `health`, `maxHealth`,
`alive`, `position` e `remove()` (só para as criaturas do próprio mod, como `removeEntity`). As criaturas que um mod
criou somem quando ele para **ou é suspenso**.

**Mapa:**

| Chamada | Permissão | O que faz |
|---|---|---|
| `arcantia.map.objects()` | — | `[{ id, key, type, name, position, door }]`. `key` é o `id` do TOML; `door` só nas portas |
| `arcantia.map.zoneOf(player)` | — | `{ id, name, pvp, safe }` ou `null` |
| `arcantia.map.teleport(player, x, y, z, yaw = 0)` | `map` | O mesmo que `player.teleport` (motivo "Teleporte do servidor"). Origem = onde o jogador está; sem alcance (o mod confere o seu); destino = `x, y, z` ([exemplo](#teleporte-por-mod-um-portal-por-comando)) |
| `arcantia.map.setDoor(objeto ou id, estado)` | `map` | `"open"`, `"closed"` (fecha **e tira a tranca**) ou `"locked"`. Não confere chave nem nível |

**Guardar dados** (permissão `storage`): `arcantia.storage.get(chave, padrão)`, `set(chave, valor)`, `delete(chave)` e
`keys(prefixo = "")`. O valor é qualquer JSON. Cada mod só vê as próprias chaves. Fica no banco (tabela
`mod_storage`), gravado até 1 s depois. Limites: 1000 chaves, chave de até 128 caracteres, 16 KiB por valor. Não guarde
dados pessoais: desinstalar o mod ou apagar uma conta não limpa esses dados.

**Outros mods:** `arcantia.emit`, `arcantia.exports` e `arcantia.mod` ([6.10](#610-mods-de-mods-mods-que-usam-outros-mods)).

**Registro e timers:** `arcantia.log(...)`, `arcantia.log.info/warn/error`, `console.log/info/debug/warn/error`;
`setTimeout`, `setInterval`, `clearTimeout`, `clearInterval` (mínimo de 50 ms, até 256 timers).

### 6.7 Limites

| | |
|---|---|
| Tempo por evento | `time_limit_ms` (esperar o servidor responder não conta, até 1 s) |
| Memória | `memory_mb` por mod; pilha JS de 512 KiB |
| Pedidos ao mundo | 500 de uma vez, depois 200 por segundo |
| Registro | 100 linhas de uma vez, depois 20 por segundo |
| Timers, comandos, eventos ouvidos, exports | 256 de cada por mod |
| Criaturas e NPCs de mods | 500 ao mesmo tempo, somando todos |
| Mensagem | até 12 linhas, cada uma com até 256 caracteres |

Um `async` que falhe dentro de um ouvinte, comando ou timer vai para o registro. Uma promessa solta, sem `await` nem
`.catch`, falha em silêncio.

### 6.8 Comandos de chat

```js
arcantia.command("nome", { help: "uma linha de ajuda", permission: "moderator" }, (player, args, raw) => { ... });
```

- Precisa da permissão `commands`. O nome vira minúsculo (letras, números, `-` e `_`, até 32).
- `permission`: `null` (todos, o padrão), `"moderator"` ou `"admin"`. O papel vem da conta no banco ou de
  `[mods] admins`. Sem papel suficiente: "Você não tem permissão para usar este comando."
- `args` é o resto da linha separado por espaços; `raw` é o resto inteiro.
- Dois mods não podem ter o mesmo comando (`o comando "x" já é do mod "y"`).
- `/ajuda` é embutido e lista os comandos que o jogador pode usar (com o `help` de cada um).
- Comandos não aparecem no chat nem ficam gravados com ele. Se um comando lança erro, o jogador vê
  "/nome falhou. O dono do servidor pode ver o erro no registro."
- Com `[mods] enabled = false`, linhas com `/` vão para o chat normal.

### 6.9 O que um mod nunca pode

- Ler ou gravar arquivos, abrir conexões de rede, rodar programas (`fetch`, `fs`, `process` e afins não existem).
- Ver IP, e-mail, senha ou token de alguém.
- Remover criaturas do `content/` ou do mapa.
- Travar o servidor: o tempo e a memória são limitados e o mundo nunca espera.
- Mandar algo **diretamente** ao jogo do jogador: tudo passa pelas funções acima ([seção 7](#7-o-que-o-servidor-muda-no-cliente)).

### 6.10 "Mods de mods": mods que usam outros mods

Cada mod roda num **contexto JavaScript isolado**: não há variáveis globais compartilhadas nem storage compartilhado.
Mesmo assim, um mod pode se apoiar em outro, de quatro formas que existem hoje:

| Recurso | Como | Para quê |
|---|---|---|
| **Dependências** | `dependencies = ["base"]` no `mod.toml` | `base` carrega antes; se ele parar, o seu para antes; se ele não carregar, o seu também não, e o painel diz o motivo (`depende de "base", que não está instalado`). Ciclos são recusados |
| **Exports** | No mod base: `arcantia.exports("nome", função ou valor)`. No outro: `arcantia.mod("base").nome(...)` | Chamar funções de outro mod de forma **síncrona**. `arcantia.mod(id)` devolve `null` se o mod não está ativo |
| **Eventos entre mods** | No mod base: `arcantia.emit("nome", ...args)`. No outro: `arcantia.on("base:nome", fn)` | Avisar quem quiser ouvir, sem saber quem é. Entregue depois do evento atual |
| **Interceptar comandos** | `arcantia.on("command", ...)` devolvendo `false` (exige `chat.filter`) | Assumir um comando de outro mod sem editar o código dele |

Regras dos exports:

- Entre mods passam valores JSON, `Player` e `Entity`; funções não.
- A função publicada roda **no mod que a publicou** (com as permissões e o storage dele) e não pode ser `async`.
- Um valor que não é função vira uma propriedade que consulta o outro mod a cada leitura.
- Chamada circular e mais de 8 chamadas aninhadas são recusadas.
- `arcantia.mod(id)` é uma fotografia dos nomes publicados **naquele momento**. Com `dependencies`, tudo o que o base
  publicou no topo do script já existe quando o seu mod carrega.

**Como "estender" um mod de outra pessoa:** declare-o em `dependencies`, ouça os eventos `"id:nome"` dele, chame os
exports e, se precisar trocar um comando, intercepte-o. Você não consegue alterar o código nem os dados dele por dentro;
se precisar disso, peça ao autor um export novo (é o jeito de um mod "abrir portas" para os outros).

**Padrão recomendado: um mod "biblioteca" + mods que o usam.** Exemplo completo:

`mods/carteira/mod.toml` (a biblioteca: guarda pontos por conta e avisa quando mudam):

```toml
id = "carteira"
name = "Carteira de pontos"
version = "1.0.0"
api = 1
permissions = ["storage"]
```

`mods/carteira/server/main.js`:

```js
"use strict";

const chave = (player) => `pontos:${player.accountId}`;

function saldo(player) {
  return arcantia.storage.get(chave(player), 0);
}

function somar(player, quantia) {
  const total = Math.max(0, saldo(player) + Number(quantia));
  arcantia.storage.set(chave(player), total);
  arcantia.emit("mudou", player, total);     // os outros ouvem "carteira:mudou"
  return total;
}

arcantia.exports("saldo", saldo);
arcantia.exports("somar", somar);
```

`mods/caca-pontos/mod.toml` (usa a biblioteca):

```toml
id = "caca-pontos"
name = "Caça aos pontos"
version = "1.0.0"
api = 1
dependencies = ["carteira"]
permissions = ["chat", "commands"]

[config.pontos]
lobo_cinzento = 5
troll_da_montanha = 50
```

`mods/caca-pontos/server/main.js`:

```js
"use strict";

const carteira = arcantia.mod("carteira");   // carregou antes, por causa de dependencies

arcantia.on("entityDied", (entity, killer) => {
  if (!killer) return;
  const pontos = arcantia.config.pontos[entity.def] ?? 0;
  if (pontos > 0) carteira.somar(killer, pontos);
});

arcantia.on("carteira:mudou", (player, total) => {
  player.sendMessage(`Seus pontos: ${total}`);
});

arcantia.command("pontos", { help: "quantos pontos você tem" }, (player) => {
  player.sendMessage(`Você tem ${carteira.saldo(player)} pontos.`);
});
```

Note que `caca-pontos` não precisa da permissão `storage`: quem guarda é a `carteira`. Um terceiro mod (uma loja que
troca pontos por itens, por exemplo) pode depender da mesma `carteira` sem conhecer o `caca-pontos`.

> O formato compatível ([6.12](#612-formato-compatível-packagejson)) usa outros nomes: `Exports.register` /
> `Imports.get` (que funcionam também com mods nativos) e eventos `@nome`, que mods nativos **não** ouvem.

### 6.11 Exemplos completos passo a passo

**1. Um comando: `/onde`** (mostra a posição e a zona; útil para montar o mapa)

1. Crie `mods/onde/mod.toml`:
   ```toml
   id = "onde"
   name = "Onde estou"
   version = "1.0.0"
   api = 1
   permissions = ["chat", "commands"]
   ```
2. Crie `mods/onde/server/main.js`:
   ```js
   "use strict";

   arcantia.command("onde", { help: "sua posição em cm e a zona" }, (player) => {
     const pos = player.position;
     if (!pos) return player.sendMessage("Ainda não sei onde você está.");
     const zona = arcantia.map.zoneOf(player);
     const xyz = [pos.x, pos.y, pos.z].map((v) => v.toFixed(0)).join(", ");
     player.sendMessage(`[${xyz}]` + (zona ? ` · ${zona.name}` : ""));
   });
   ```
3. Painel → **Mods** → **Recarregar todos**. No jogo, digite `/onde`. O texto `[x, y, z]` pode ser colado direto num
   `position` do TOML.

**2. Um evento: prêmio por derrotar o troll**

```toml
# mods/premio-do-troll/mod.toml
id = "premio-do-troll"
name = "Prêmio do troll"
version = "1.0.0"
api = 1
permissions = ["chat", "items"]
```

```js
// mods/premio-do-troll/server/main.js
"use strict";

arcantia.on("entityDied", (entity, killer) => {
  if (!killer || entity.def !== "troll_da_montanha") return;
  const coube = killer.giveItem("pocao_edurus", 1, "caçador de trolls");
  killer.addGold(100, "caçador de trolls");
  arcantia.world.broadcast(`${killer.nickname} derrotou ${entity.name}!`);
  if (coube === 0) killer.sendMessage("Seu inventário está cheio: a poção se perdeu.");
});
```

**3. Um mod que usa o mapa: arena com portão e atalho**

Pressupõe, no mapa, a zona `arena_de_duelos` (de `config/mapa/exemplo.toml`) e uma porta com `id =
"portao_da_arena"` (crie-a no editor).

```toml
# mods/arena/mod.toml
id = "arena"
name = "Arena"
version = "1.0.0"
api = 1
permissions = ["chat", "commands", "map"]

[config]
entrada = [361000.0, -457200.0, -78069.0]   # onde /arena leva o jogador
abre = 20                                     # o portão abre às 20h (hora do jogo)
fecha = 22
```

```js
// mods/arena/server/main.js
"use strict";

const { entrada, abre, fecha } = arcantia.config;
const portao = () => arcantia.map.objects().find((o) => o.key === "portao_da_arena");

// Portão aberto só no horário, e trancado no resto do dia.
arcantia.on("tickMinute", (time) => {
  const p = portao();
  if (!p) return;
  const quer = time.hour >= abre && time.hour < fecha ? "open" : "locked";
  if (p.door !== quer) arcantia.map.setDoor(p.id, quer);
});

arcantia.on("zoneEntered", (player, zone) => {
  if (zone.id === "arena_de_duelos") player.sendMessage("Duelos liberados aqui. Boa sorte!");
});

arcantia.command("arena", { help: "vai até a entrada da arena" }, (player) => {
  if (!player.alive) return player.sendMessage("Espere reaparecer.");
  player.teleport(entrada[0], entrada[1], entrada[2], 90);
});

arcantia.command("portao", { help: "abre ou tranca o portão", permission: "moderator" }, (player, args) => {
  const p = portao();
  if (!p) return player.sendMessage("Não há portão no mapa.");
  const estado = args[0] === "abrir" ? "open" : "locked";
  arcantia.map.setDoor(p.id, estado);
  player.sendMessage(`Portão: ${estado}.`);
});
```

Para ser moderador do `/portao`, ponha o seu apelido em `[mods] admins` (administrador passa no teste de moderador).

### 6.12 Formato compatível (`package.json`)

Com `[mods] compat = true`, o servidor também lê pastas com um `package.json` que tenha o bloco `mafiahub`
(`sharedScripts`, `serverScripts`/`server`, `resourceDependencies`, `exports`). É uma camada **escrita do zero** que
traduz os nomes mais usados por scripts de servidor simples para a API `arcantia`: `Events` (`playerConnected`,
`playerDisconnected`, `playerDied`, `npcDied`, `chatMessage`, `chatCommand`, `resourceStart`, `resourceStop`),
`PlayerManager`, `World`, `Chat`, `Exports`, `Imports`, `ExecutionEnvironment`, `console` e timers. Nesses mods **não
existe** o global `arcantia`, e qualquer nome não coberto lança "não suportado pela camada de compatibilidade".

Esses recursos não declaram permissões: eles **não têm nenhuma** até você escrever, por exemplo,
`exemplo-compativel = ["chat"]` em `[mods.permissions]`. Vem desligado por causa de licença: ler um formato não dá
direito sobre o conteúdo. Confira a licença de cada recurso que instalar. Detalhes em
[docs/mods.md](docs/mods.md#recursos-no-formato-packagejson).

---

## 7. O que o servidor muda no cliente

O servidor fala com o mod do cliente por **mensagens** (protocolo v6). Abaixo, o que cada grupo faz no jogo, de forma
simples. Você aciona tudo isso pelo conteúdo, pelo mapa, pelos mods ou pelo painel; nunca diretamente.

| O que acontece no jogo | Mensagens | Quem aciona |
|---|---|---|
| Entrar: nome do servidor, MOTD, regras, vida, nível, XP, inventário, feitiços, catálogo de itens, hora e travas liberadas | `Welcome`, `ChatHistory`, `NativeRules`, `Waypoints` | O servidor, ao entrar |
| Outros jogadores aparecem, andam e saem (bonecos) | `PlayerJoined`, `PlayerUpdated`, `PlayerLeft` + datagrama `Snapshot` | Automático (área de interesse) |
| Chat e avisos | `Chat`, `Notice`, `Kicked` | Jogadores, painel, mods (`sendMessage`, `broadcast`, `kick`) |
| Criaturas e NPCs aparecem, andam e somem | `EntitiesSpawned`, `EntitiesDespawned` + datagrama `Entities` | `content/`, `mapa/`, mods (`spawnEntity`) |
| Combate: efeito de feitiço, dano, vida, morte, reaparecer | `SpellCast`, `SpellRejected`, `Damaged`, `VitalsChanged`, `Died`, `Respawned` | Regras do servidor |
| XP e nível (feitiços novos vão para a barra) | `ExperienceGained` | Abates, PvP |
| Inventário, itens recebidos, conversa e loja | `Inventory`, `ItemsReceived`, `Dialogue`, `PurchaseCompleted`, `PurchaseRejected` | Saque, baús, lojas, mods |
| Hora do dia e clima | `WorldTime` | `[world]`, mods (`setTime`, `setWeather`) |
| Objetos do mapa aparecem, somem e mudam (porta abre, baú esvazia) | `MapObjectsSpawned`, `MapObjectsDespawned`, `MapObjectChanged` | `mapa/`, editor, mods (`setDoor`) |
| Atores nativos escondidos ou atravessáveis | `NativeRules` | `[[native]]` |
| Lista de viagem rápida (menu F8) | `Waypoints` | `[[waypoint]]` |
| Teleporte do personagem | `Teleported` | Teleportes, viagem rápida, editor, mods (`teleport`) |
| Faixa "Você entrou em ..." | `ZoneChanged` | `[[zone]]` |
| Importação do mapa do jogo | `MapExportRequest` | Editor do painel |
| Aparência do personagem | `LookSaved`, `LookRejected` | Criação do personagem |

**HUD e teclas do jogador** (em `%LOCALAPPDATA%\arcantia\data\mod.toml`, seção `[keys]`): **Enter** chat, **F2** lista de
jogadores, **F3** inventário, **F4** interagir (NPC, porta, baú, ponto de viagem), **F6** reaparecer, **F8** viagem
rápida. Tudo o que o servidor mostra (avisos, chat, inventário, loja, zona) é desenhado pelo HUD do Arcantia por cima
do jogo.

**Limites de hoje:**

- O inventário é o do **servidor** (F3): itens não entram no inventário nativo do jogo.
- O servidor não cria janelas novas do jogo; ele usa o HUD do Arcantia.
- O servidor não manda "chame a função X do jogo": cada coisa que o cliente faz no jogo é um caso programado no mod.
- O cliente nunca destrói um ator nativo (só esconde ou tira a colisão).
- O cliente cria atores de qualquer classe do jogo pelo nome (`archetype`), mas sem a IA do jogo.
- O cliente não decide dano, abate nem progresso: ele só relata.

Para algo que não está na tabela, é preciso uma mensagem nova ([8.4](#84-mensagem-nova-servidorcliente)).

---

## 8. Estendendo em código (fork)

O código é livre (MIT ou Apache-2.0). Num fork, você pode acrescentar sistemas inteiros. Antes, leia o
[CLAUDE.md](CLAUDE.md) (regras do repositório), [docs/architecture.md](docs/architecture.md) e o
[guia para agentes de IA](docs/ia.md). Cada receita abaixo tem uma skill em `.claude/skills/<nome>/SKILL.md` com o
passo a passo completo; elas servem tanto para pessoas quanto para agentes de IA.

**Regras que valem para tudo:**

- O servidor revalida tudo o que vem do cliente e nunca confia em posição, velocidade, apelido ou texto.
- Estado de jogo só no ator `World` (`crates/arcantia-server/src/world/`), alterado por comandos (`WorldCmd`). Nada de
  `Mutex` nem de banco dentro do ator: banco vai por `PersistCmd` → `persist_loop`.
- Tudo o que é por tick ou por jogador passa pela área de interesse e respeita as filas (skill `performance`).
- Lógica que não toca o jogo é pura e testada.
- Depois de mudar algo que o dono pode criar ou customizar, **atualize este arquivo** ([seção 12](#12-como-este-arquivo-é-mantido)).

### 8.1 Tipo novo de conteúdo (ou campo novo)

Skill `server-content`.

1. Modelo em `crates/arcantia-server/src/content/model.rs` (`#[serde(default)]` para campos opcionais; mantenha
   `deny_unknown_fields`).
2. Validação em `content/validate.rs`, com testes de aceitação e de rejeição em `content/tests.rs` (mensagens em pt-BR
   com arquivo, entrada e campo).
3. Uso no mundo (`world/entities.rs`, `combat.rs`, `economy.rs`, `progression.rs`). Se o cliente precisa saber, siga
   [8.4](#84-mensagem-nova-servidorcliente).
4. Exemplo em `config/content/` e tabela em `config/content/README.md`.
5. `cargo test -p arcantia-server`.

### 8.2 Tipo novo de objeto no mapa (ex.: uma alavanca)

Skill `map-system`.

1. Protocolo: variante **no fim** de `MapObjectKind` (e de `MapObjectState`) em `crates/arcantia-protocol/src/world_map.rs`;
   `PROTOCOL_VERSION` + 1.
2. TOML: variante em `ObjectType` em `crates/arcantia-server/src/map/model.rs` (+ uma `*Def` própria, se tiver campos).
3. Validação em `validate_map` (`crates/arcantia-server/src/map/mod.rs`).
4. Mundo: `crates/arcantia-server/src/world/map/` (estado, interação, envio em lotes por área de interesse).
5. Editor: `crates/arcantia-host/src/map_editor/`.
6. Mod: `crates/arcantia-mod/src/sync/map.rs` (puro, testado) e `game/ue_bridge/map.rs` (o jogo).
7. Docs: `docs/map.md`, `docs/protocol.md`, `docs/painel.md` e este arquivo. Depois, o jogo real.

### 8.3 Função nova na API dos mods

Skill `server-mods`. Modelo real para copiar: `arcantia.map.teleport`.

1. `crates/arcantia-server/src/mods/js/api.js`: o método chama `host("<area>.<operação>", { ... })`, sem regras.
2. `crates/arcantia-server/src/mods/manager.rs`, em `world_request`: a operação, com `Some(Permission::X)` se muda algo
   (permissão nova: `mods/permissions.rs`, com descrição em pt-BR).
3. `crates/arcantia-server/src/world/mods.rs`: variante em `ModAction` e braço em `World::mod_action` que confere tudo.
4. Evento novo: variante em `ModEvent`, envio com `try_send` e entrega no `manager.rs` (e o nome em `BUILTIN` no
   `api.js`).
5. Testes em `crates/arcantia-server/tests/mods.rs` (com e sem permissão).
6. `docs/mods.md` e este arquivo. `js/compat.js` só se o nome existir no formato `package.json`, escrito do zero.

Um mod nunca ganha disco, rede, processos, nem IP, e-mail ou token de alguém.

### 8.4 Mensagem nova servidor→cliente

Skills `server-to-client-system` (a receita ponta a ponta, com o mapa v6 como exemplo) e `protocol-change`.

1. Variante **no fim** de `ServerMessage` em `crates/arcantia-protocol/src/messages.rs` (postcard codifica pelo índice:
   reordenar quebra tudo). `PROTOCOL_VERSION` + 1 em `crates/arcantia-protocol/src/lib.rs`.
2. Testes de roundtrip e de tamanho em `codec.rs`; `docs/protocol.md`.
3. Canal certo: eventos que não podem se perder → stream de controle; estado contínuo → datagrama (< ~1200 bytes).
4. Servidor: envio pelo mundo (`send`, `broadcast` ou só para quem está perto).
5. Mod: braço em `Client::on_message` (`crates/arcantia-mod/src/runtime/mod.rs`; o compilador obriga), lógica em
   `sync/`, método novo no trait `GameBridge` (com implementação padrão), chamada ao jogo em `game/ue_bridge/`, HUD em
   `hud/`.
6. Bot (`tools/arcantia-bot`) e launcher, se usarem a mensagem.

Servidor, launcher e mod da mesma versão andam juntos: com versões diferentes, o jogador é recusado.

### 8.5 Função nova do jogo no mod

Skills `client-mod` e `sdk-dump`.

1. Ache no dump, sem inventar nome nem offset: `cargo sdk-inspect <Classe> --own --functions` ou
   `cargo run -p arcantia-sdk-gen -- find "<regex>" --members`.
2. Se a classe não está exposta: entrada em `sdk/bindings.toml` (com comentário), `cargo sdk-gen`, e commit do
   `crates/arcantia-sdk/src/generated.rs` junto (`cargo sdk-check` confere). Classes `BP_*_C` não entram aí: são achadas pelo
   nome em tempo de execução.
3. A função vai em `REQUIRED_FUNCTIONS` (`crates/arcantia-mod/src/game/ue_bridge/mod.rs`).
4. Chamada por reflexão, **na game thread**, até 1 ms por tick; nunca por endereço do dump.
5. Método novo no `GameBridge` com implementação padrão; `runtime` e `sync` nunca tocam `ue::*`.
6. Testes com ponte falsa (`crates/arcantia-mod/tests/`) e o jogo real. Até lá: "compila, mas não foi validado no jogo".

### 8.6 Migração de banco

Skill `server-db`.

1. Arquivo **novo** `crates/arcantia-server/migrations/00NN_<nome>.sql` (o próximo é `0015`). Nunca edite uma migração já
   aplicada.
2. Linha na tabela de `crates/arcantia-server/migrations/README.md`.
3. Código em `src/db/<domínio>.rs` (MySQL e memória) e o equivalente em `MemoryDb`.
4. Teste em `src/db/tests.rs`; o mundo grava por `PersistCmd`.
5. Dado sensível: senha em Argon2id, token em SHA-256, IP cifrado.

### 8.7 Opção nova de configuração e painel

1. Campo e validação em `crates/arcantia-server/src/config.rs`.
2. Comentário em pt-BR em `config/server.example.toml` (o modelo é embutido no binário).
3. Painel: `crates/arcantia-host/src/settings.rs` (`SettingsForm`, `from_config`, `apply_to`, teste de roundtrip) e
   `App::settings_tab` em `crates/arcantia-host/src/app.rs`.
4. `cargo test -p arcantia-server -p arcantia-host`. A opção entra na [seção 3](#3-configuração-servertoml) deste arquivo.

### 8.8 Comandos úteis

```bash
cargo build                           # servidor, painel e ferramentas
cargo build --workspace               # tudo (inclusive mod e launcher, no Windows)
cargo test -p <crate>
cargo clippy -p <crate> --all-targets -- -D warnings
cargo fmt --all
```

---

## 9. Testar

### 9.1 Servidor local

```bash
cargo run -p arcantia-server -- --config config/server.example.toml   # console
cargo run -p arcantia-host -- --config config/server.example.toml     # painel
```

Para testes sem banco, use `[database] mode = "memory"` (contas e progresso somem ao reiniciar). `--metrics-every <s>`
registra as métricas do servidor de console a cada N segundos.

### 9.2 Servidor de teste isolado (`tools/dev-game/test-server.ps1`)

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools/dev-game/test-server.ps1 start -Fresh -Mods
powershell -NoProfile -ExecutionPolicy Bypass -File tools/dev-game/test-server.ps1 status
powershell -NoProfile -ExecutionPolicy Bypass -File tools/dev-game/test-server.ps1 stop
```

- `start` gera um `server.toml` só local (`127.0.0.1`, sem UPnP, banco em memória), copia `config/content` e
  `config/mapa` (e `config/mods`, com `-Mods`), sobe o servidor escondido e mostra o PID e o **fingerprint**.
- Opções: `-Port <n>` (padrão 17777; outras portas usam `%TEMP%\arcantia-teste-<porta>`), `-Fresh` (apaga a pasta de teste),
  `-Pvp no_pvp|pvp|pvp_enforced`, `-Mods`, `-Dir <pasta>`, `-Exe <arcantia-server.exe>`.
- `stop` encerra só o PID que ele criou. Registros em `srv.log` e `srv.err.log` na pasta de teste.
- Precisa do servidor compilado (`cargo build --release -p arcantia-server`).

### 9.3 Jogadores falsos (`arcantia-bot`)

```bash
cargo run --release -p arcantia-bot -- --address 127.0.0.1:17777 --fingerprint <hex> --count 20 --pattern wander
```

Opções: `--count`, `--center x,y,z`, `--radius`, `--pattern circle|wander|stopgo`, `--spell <id>` (lança na criatura
mais perto), `--cast-every`, `--pvp`, `--chat-every <s>` (bom para testar mods de chat), `--rate`, `--loss`,
`--report-every`, `--password`, `--invite-code`, `--tokens <arquivo>`. As contas se chamam `Bot 1`, `Bot 2`...

Bots são ótimos para testar mods: `playerJoin`, chat, comandos, mortes e saque acontecem sem abrir o jogo.

### 9.4 Console de desenvolvimento do mod

Para investigar o jogo (classes, objetos, funções), compile o mod com a feature `dev-console` (**nunca** em pacotes):

```bash
cargo build --release -p arcantia-mod --features arcantia-mod/dev-console
```

O console lê comandos de `%LOCALAPPDATA%\arcantia\data\dev\cmd.txt` e responde em `out.txt`. O atalho é
`python tools/dev-game/hl.py "near 1500" "classes BP_Door"`. Comandos úteis para quem monta conteúdo:

| Comando | Para quê |
|---|---|
| `near [raio cm] [texto]` | Atores em volta do jogador, com classe e posição (ótimo para achar `archetype` e coordenadas) |
| `classes <regex>` | Classes carregadas no jogo |
| `map spawn <classe> [escala]` | Cria um ator 3 m à frente, para ver como a classe fica; `map list` e `map clear` |
| `export [raio cm]` | O que a importação do editor enviaria |
| `find`, `inst`, `props`, `funcs`, `call`, `trace`, `mem`, `names`, `dump`, `wait` | Investigação avançada (skill `client-mod`) |

### 9.5 Testar no jogo real

Roteiro seguro (backup dos saves, servidor próprio, processos só pelo PID): [tools/dev-game/README.md](tools/dev-game/README.md)
e a skill `game-testing`. Tudo o que depende do jogo (classes, objetos do mapa, portas, teleporte) só está
comprovado depois desse teste.

### 9.6 Testes automáticos

```bash
cargo test -p arcantia-server                     # inclui exemplos de config/content e config/mapa validados
cargo test -p arcantia-server --test mods         # mods de teste rodando num servidor real
cargo test -p arcantia-mod                        # o mod do cliente com ponte falsa
```

O teste `shipped_examples_are_valid` garante que os exemplos de `config/content` validam; o mesmo vale para
`config/mapa/exemplo.toml`. Num fork, mantenha os seus exemplos nesse padrão.

---

## 10. Publicar e compartilhar

### 10.1 Gerar os pacotes

```bat
build.bat               :: release + builds\launcher, builds\server e os .zip
build.bat --check       :: antes: fmt, sdk-check, clippy e todos os testes
build.bat --no-mysql    :: sem o MySQL gerenciado
```

No Linux: `sh ./build.sh` (servidor de console + `.tar.gz`). O mod, o launcher e o servidor da mesma versão andam
juntos. Detalhes: skill `release-build` e [docs/development.md](docs/development.md).

### 10.2 Licença e termos

- O código do Arcantia é **MIT ou Apache-2.0**, à sua escolha ([LICENSE-MIT](LICENSE-MIT),
  [LICENSE-APACHE](LICENSE-APACHE)). Fork, mudanças, servidores públicos ou privados, mods e conteúdo próprios são
  permitidos; mantenha os avisos de copyright.
- Leia os [TERMOS-DE-USO.md](TERMOS-DE-USO.md) e o [AVISO-LEGAL.md](AVISO-LEGAL.md). O Arcantia não é o jogo nem é
  afiliado à Warner Bros. Games; cada jogador precisa de uma cópia legítima do Hogwarts Legacy.
- **Proibido:** contornar DRM, distribuir arquivos do jogo (executáveis, `.pak`, modelos, texturas, áudio, textos),
  liberar conteúdo pago, afetar serviços online ou lojas, coletar dados de jogadores sem consentimento.
- **Quem hospeda** é responsável pelo servidor, pelos mods instalados e pelos dados dos jogadores.
- O MySQL do pacote é GPLv2 (`mysql\LICENSE`).

### 10.3 Boas práticas para compartilhar conteúdo, mapas e mods

- **Conteúdo e mapa são texto**: compartilhe os `.toml`. Uma camada de mapa por tema (`mapa/vila-do-norte.toml`) é
  fácil de instalar e não conflita com o `mundo.toml` de quem recebe.
- **Ids com prefixo** evitam colisões entre pacotes de pessoas diferentes: `vn_lobo`, `vn_porta_1`. Ids repetidos
  impedem o servidor de subir.
- **Diga do que depende**: itens e criaturas que o seu mapa usa (`key_item`, `loot`, `entity`) precisam existir no
  `content/` de quem instala. Mande os dois juntos.
- **Mods**: uma pasta por mod, `id` igual à pasta, `permissions` mínimas, `[config]` para o que o dono deve ajustar,
  `description` clara. Se outros mods podem usar o seu, documente os `exports` e os eventos (`"seu-id:nome"`).
- Cite as classes do jogo (`archetype`, `effect`) que você testou no jogo, e quais não.
- Nunca inclua arquivos do jogo, chaves, `data\` (banco e certificado) nem dados de jogadores.
- Não use nomes, brasões ou logos oficiais da franquia de modo que pareça oficial. Citar o nome do jogo para dizer
  com o que funciona é permitido.
- Licencie o que você publica (qualquer licença sua; MIT ou Apache-2.0 combinam com o projeto).

---

## 11. Ainda não é possível (e como seria feito)

Planejamento geral: [docs/roadmap.md](docs/roadmap.md).

| Ainda não dá para... | O que existe hoje | Como seria feito |
|---|---|---|
| Recarregar `content/` sem reiniciar | Spawns em `mapa/` publicados ao vivo; criaturas por mod (`spawnEntity`) | Recarga do `ContentPack` por um comando do mundo (fork, [8.1](#81-tipo-novo-de-conteúdo-ou-campo-novo)) |
| Editar conteúdo pelo painel | Só por arquivo | Aba nova no `arcantia-host` |
| Usar, equipar ou vender itens; trocar entre jogadores; raridade e categorias | Itens são saque, mercadoria, chave e moeda de mods | Campos novos em `[[item]]` + mensagens novas ([8.1](#81-tipo-novo-de-conteúdo-ou-campo-novo), [8.4](#84-mensagem-nova-servidorcliente)) |
| Pôr itens no inventário nativo do jogo | Inventário do servidor no HUD (F3) | Funções do jogo no mod ([8.5](#85-função-nova-do-jogo-no-mod)) |
| Missões, árvores de diálogo, facções; papéis `quest_giver`, `trainer`, `guard` com efeito | Falas em lista e loja | Tipo novo de conteúdo + sistema no mundo; parte disso dá para fazer com mods (comandos, storage) |
| Dar XP, curar ou ferir jogadores por mod | Mods dão itens, ouro e teleportam | Função nova na API ([8.3](#83-função-nova-na-api-dos-mods)) |
| Criar ou mover objetos do mapa por mod | Mods leem objetos, abrem/trancam portas e teleportam | Função nova na API sobre `apply_map` ([8.3](#83-função-nova-na-api-dos-mods)) |
| Mudar regras (PvP, rates) com o servidor no ar | Zonas com `pvp` próprio; tudo do `server.toml` exige reinício | Comando novo no mundo + painel ([8.7](#87-opção-nova-de-configuração-e-painel)) |
| Storage compartilhado entre mods, `require` de outro mod | Exports, eventos entre mods e dependências ([6.10](#610-mods-de-mods-mods-que-usam-outros-mods)) | Use um mod "biblioteca" que guarda e exporta |
| Mods com disco, rede ou processos | Nada (por segurança, de propósito) | Não está planejado |
| Scripts que rodam no cliente; janelas próprias no jogo | Avisos e chat pelo HUD | Mensagens novas + HUD ([8.4](#84-mensagem-nova-servidorcliente)); "scripts no cliente" está no roadmap |
| Recarga automática de mods ao salvar o arquivo | **Recarregar** na aba Mods | Observador de arquivos no servidor |
| Canais de chat (local, casa, privado), silenciar, filtro embutido | Chat global único; filtro por mod (`chat.filter`) | Mensagens e regras novas no chat |
| Comandos de administração embutidos (`/kick`) e pelo console | Painel + comandos criados por mods | Roadmap: comandos de administração pelo console |
| Dar papel de moderador pelo painel | `[mods] admins` e o papel no banco | Roadmap: papel de moderador pelo painel |
| Persistir portas, baús, estoque das lojas, vida, recargas e hora | Ficam em memória até reiniciar | Migração + `PersistCmd` ([8.6](#86-migração-de-banco)); roadmap: vida/recargas e estoque |
| Linha de visão e terreno (criaturas que contornam obstáculos) | Alcance só por distância, criaturas em linha reta | Roadmap |
| Animação de baú nativo; destruir atores nativos | Baú muda a dica; nativos só escondidos | Função do jogo no mod; destruir nativos não está planejado |
| Lista pública de servidores no launcher | Endereço passado pelo dono | Roadmap (opcional, sem telemetria) |
| Tirar o "F" nativo de um baú do jogo usado no mapa | O F4 do servidor funciona; o F do jogo ainda abre o baú com o saque nativo (só no inventário local do jogo) | Função do jogo no mod ([8.5](#85-função-nova-do-jogo-no-mod)); detalhes em [docs/map.md](docs/map.md#validado-no-jogo-real-18122026-mapa-de-configmapa-um-jogador) |
| Ter certeza de que o mapa v6 funciona com dois jogadores e regras nativas de um mapa real | Objetos, porta, baú, zona, teleporte por área e por mod, rótulos, F8 e `export` validados no jogo com um jogador | Validação no jogo ([9.5](#95-testar-no-jogo-real)) |

---

## 12. Como este arquivo é mantido

Este arquivo é a porta de entrada de quem cria para o próprio servidor. Ele precisa acompanhar o código.

**Regra permanente:** todo sistema novo, ou mudança no que o dono ou o desenvolvedor de servidor pode criar e
customizar, atualiza o `INSTRUCTIONS.md` **no mesmo trabalho**. Isso inclui:

- campo novo ou tipo novo em `content/` ou `mapa/`;
- opção nova no `server.toml` ou no painel;
- função, evento ou permissão nova na API dos mods (`arcantia.*`);
- mensagem nova do servidor para o cliente (o que o servidor consegue mudar no jogo);
- algo que saiu da seção 11 porque passou a existir (ou entrou nela).

A regra está na definição de pronto do [CLAUDE.md](CLAUDE.md), no [guia para agentes](docs/ia.md), nas skills que
criam sistemas (`server-to-client-system`, `map-system`, `server-content`, `server-mods` e `parallel-agents`) e num
lembrete automático (`.claude/hooks/remind.mjs`) que aparece ao editar `api.js`, `config/content/`, `content/`,
`map/model.rs` ou `messages.rs`.

Como atualizar:

1. Ponha o recurso na seção certa, com um exemplo que **valida** (de preferência copiado de `config/`).
2. Atualize a tabela "Quero fazer X" ([1.3](#13-quero-fazer-x-onde-e-como)) se for algo novo para o dono.
3. Tire da seção 11 o que passou a existir.
4. Confira cada nome no código: este arquivo não pode citar campo, função ou tecla que não existe.

As referências detalhadas continuam nos docs de cada sistema ([map.md](docs/map.md), [mods.md](docs/mods.md),
[painel.md](docs/painel.md), [config/content/README.md](config/content/README.md)); aqui fica o caminho didático.

---

## 13. Glossário

| Termo | Significado |
|---|---|
| **archetype** | Nome curto de uma classe do jogo (ex.: `BP_Troll_Forest_C`) que o cliente usa para desenhar uma criatura, NPC ou objeto. Para pessoas: `Classe:Personagem` |
| **área de interesse** | O que cada jogador recebe: só o que está perto (até `view_distance`) e até `max_visible_*` itens |
| **ator** | (1) Um objeto vivo no mundo do jogo (Unreal Engine). (2) O `World` do servidor, que processa comandos um de cada vez |
| **autoridade / fonte de verdade** | O servidor decide e guarda tudo; o cliente só aplica e relata |
| **camada** | Cada `.toml` da pasta `mapa/`; o servidor soma todas |
| **cm** | A unidade de distância do jogo e dos arquivos (100 cm = 1 m) |
| **conteúdo** | Criaturas, NPCs, itens, feitiços e spawns em `content/` |
| **dump / SDK** | A lista de classes, campos e funções do jogo, extraída por nós (`sdk/headers-1613387`), e os tipos Rust gerados dela |
| **effect** | Classe nativa de um feitiço (ex.: `ConfringoSpellTool`) |
| **fingerprint** | A "impressão digital" do certificado do servidor, que o launcher confere |
| **game thread** | A linha de execução principal do jogo; o mod só mexe no jogo a partir dela |
| **GameBridge** | O trait que separa a lógica do mod do acesso à memória do jogo |
| **launcher** | O programa do jogador: escolhe o servidor, entra na conta e abre o jogo com o mod |
| **mod do cliente** | A DLL `arcantia_mod.dll`, injetada no jogo |
| **mod do servidor** | Um script JavaScript em `mods/<id>/` |
| **nativo** | O que já existe no jogo (atores, NPCs, travas, viagem rápida `FT_*`), em oposição ao que o servidor cria |
| **painel** | `arcantia-host`, a interface gráfica do servidor |
| **permissão** | O que um mod do servidor pode mudar (`chat`, `items`, `map`...) |
| **protocolo** | As mensagens entre servidor e cliente (versão 6). Versões diferentes não conversam |
| **publicar** | Aplicar o mapa do editor no servidor no ar, sem reiniciar |
| **rates** | Multiplicadores de XP, saque e renascimento |
| **spawn** | Ponto onde criaturas ou NPCs aparecem (e renascem) |
| **tick** | Uma volta do servidor (20 por segundo, por padrão) |
| **trava (unlock)** | Recurso do jogo liberado por nome no `LockManager` (`[gameplay] game_unlocks`) |
| **waypoint** | Ponto de viagem rápida do servidor (menu F8) |
| **WorldCmd** | Um comando para o ator do mundo; é como painel, sessões e mods pedem mudanças |
| **zona** | Área do mapa com regras de PvP, segurança e renascimento |
