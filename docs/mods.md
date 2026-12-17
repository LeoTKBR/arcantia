# Mods do servidor

Scripts em JavaScript que reagem ao jogo e criam comandos, instalados pelo dono do servidor. Nada é enviado
aos jogadores: eles só veem o resultado (mensagens, itens, criaturas, hora, clima).

Por que é assim: [ADR 0015](adr/0015-mods-do-servidor.md). Exemplos prontos: [config/mods](../config/mods).

## Para o dono do servidor

1. Copie a pasta do mod para `mods/`, ao lado do `server.toml`. O nome da pasta é o id do mod.
2. No painel, aba **Mods** → **Recarregar todos** (ou reinicie o servidor).
3. Confira as permissões que ele pede. Para limitar, use `[mods.permissions]`.

Instale só o que você confia. Um mod não alcança o seu computador (sem disco, rede ou programas) nem vê senhas,
e-mails ou IPs, mas pode fazer tudo o que as permissões dele deixam: ler o chat, dar itens, expulsar.

### `[mods]` no `server.toml`

Lido quando o servidor inicia (ligar e desligar pelo painel vale na hora).

| Opção | Padrão | O que faz |
|---|---|---|
| `enabled` | `true` | Carrega os mods |
| `dir` | `"mods"` | Pasta, uma por mod |
| `disabled` | `[]` | Mods desligados, pelo nome da pasta |
| `compat` | `false` | Lê também recursos `package.json` ([abaixo](#recursos-no-formato-packagejson)) |
| `time_limit_ms` | `50` | Tempo máximo de um mod por evento (carregar: 10 vezes isso) |
| `memory_mb` | `32` | Memória de cada mod |
| `max_errors` | `10` | Eventos seguidos com erro até suspender |
| `command_prefix` | `"/"` | O que marca um comando no chat |
| `admins` | `[]` | Contas que usam os comandos de administrador |
| `[mods.permissions]` | vazio | Teto por mod: `boas-vindas = ["chat"]` |

### Quando algo dá errado

Um mod com erro não derruba o servidor nem os outros. O painel mostra o estado:

| Estado | Significa |
|---|---|
| rodando | Carregado. Se houve erros, aparecem a contagem e o último |
| desligado | Está em `disabled` |
| com erro | Não carregou (manifesto, sintaxe, dependência). Conserte e recarregue |
| suspenso | Errou `max_errors` eventos seguidos. Recarregar tenta de novo |

Erros e `hlmp.log` vão para o registro do servidor (`data/logs`), com o id do mod.

## Escrevendo um mod

```
mods/
  boas-vindas/
    mod.toml
    server/main.js
```

```toml
id = "boas-vindas"              # igual ao nome da pasta: a-z, 0-9, - e _
name = "Boas-vindas"
version = "1.0.0"
author = "Você"                 # opcional
description = "Saúda quem entra"  # opcional
api = 1                         # versão desta API
main = ["server/main.js"]       # executados em ordem (este é o padrão)
dependencies = []               # ids que precisam carregar antes
permissions = ["chat", "commands"]

[config]                        # livre: chega como hlmp.config
saudacao = "Olá, {nome}!"
```

```js
hlmp.on("playerJoin", (player) => {
  player.sendMessage(hlmp.config.saudacao.replace("{nome}", player.nickname));
});

hlmp.command("online", { help: "quem está aqui" }, (player) => {
  player.sendMessage(`${hlmp.players.list().length} online`);
});
```

JavaScript moderno (ES2023), no motor QuickJS. Arquivos do mod são carregados com `require("./arquivo")`
(CommonJS, `.js`, `.cjs` e `.json`); `import` não funciona. TypeScript precisa ser compilado antes. Não existem
`process`, `fetch`, `fs` nem pacotes do npm (um pacote sem dependências do Node pode ser empacotado junto).

### Permissões

Ler é livre. Mudar algo ou falar com os jogadores exige a permissão no `mod.toml`; sem ela, a chamada lança um
erro que diz qual falta.

| Permissão | Libera |
|---|---|
| `chat` | `sendMessage`, `broadcast` |
| `chat.filter` | Cancelar ou trocar mensagens e cancelar comandos |
| `commands` | `hlmp.command` |
| `world` | `setTime`, `setWeather` |
| `items` | `giveItem`, `takeItem`, `addGold` |
| `npcs` | `spawnEntity`, `removeEntity` |
| `players.kick` | `kick` |
| `storage` | `hlmp.storage` |

### Eventos

`hlmp.on(evento, fn)`, `hlmp.once(evento, fn)`, `hlmp.off(evento, fn)`.

| Evento | Argumentos | Quando |
|---|---|---|
| `playerJoin` | `player` | Entrou no mundo |
| `playerLeave` | `player` | Saiu |
| `chat` | `player, text` | Antes de a mensagem ser distribuída. Retorne `false` para cancelar ou um texto para trocar |
| `command` | `player, name, args, raw` | Antes de qualquer comando. Retorne `false` para cancelar |
| `playerDied` | `player, killer` | `killer`: `{ kind: "player", player }`, `{ kind: "entity", entity }` ou `null` |
| `entityDied` | `entity, killer` | `killer`: o jogador, ou `null` se já saiu |
| `levelUp` | `player, level, previous` | Subiu de nível |
| `tickMinute` | `time` | A cada minuto real; `time` como em `hlmp.world.time` |
| `modStop` | — | O mod vai parar (desligado, recarregado ou servidor encerrando) |
| `id:nome` | os que foram enviados | Evento de outro mod (`hlmp.emit`) |

Os eventos chegam logo depois de acontecer; só `chat` e `command` podem impedir algo. Enquanto algum mod ouve
`chat`, cada mensagem espera a decisão por até meio segundo e depois passa sem filtro. Retornar uma promessa
não cancela: a decisão precisa ser imediata. O texto trocado segue as regras do chat (256 caracteres).

### Comandos

`hlmp.command(nome, { help, permission }, fn)` com `fn(player, args, raw)`: `args` são as palavras e `raw` o
texto como foi digitado.

- `permission`: ausente (todos), `"moderator"` ou `"admin"`. Vem do papel da conta no banco ou de
  `[mods] admins`.
- Maiúsculas não importam no nome. Dois mods não podem criar o mesmo comando.
- Uma linha com `/` nunca aparece no chat nem fica gravada com ele.
- `/ajuda` lista os comandos que a pessoa pode usar (um mod pode criar o próprio `ajuda`).

### Jogadores

`hlmp.players.list()`, `hlmp.players.get(id)` e `hlmp.players.find(apelido)` (os dois últimos: `null` se não
estiver online).

| Membro | |
|---|---|
| `id` | Número desta entrada no servidor. Muda ao reconectar |
| `accountId` | Número da conta. Use este para guardar dados |
| `nickname`, `house`, `gender`, `role` | `house`: `"Gryffindor"`, `"Hufflepuff"`, `"Ravenclaw"`, `"Slytherin"` ou `"Unknown"` |
| `online`, `alive`, `level`, `experience`, `health`, `maxHealth`, `gold`, `position` | Valores atuais. `position` é `{ x, y, z }` em cm, ou `null` antes da primeira |
| `inventory()` | `{ gold, items: [{ item, quantity }] }` |
| `sendMessage(texto)` | Aviso só para ele, até 12 linhas. `false` se não foi entregue |
| `kick(motivo)` | Expulsa (pode entrar de novo) |
| `giveItem(item, quantidade, motivo)` | `item` é um id de `content/`. Retorna quantos couberam |
| `takeItem(item, quantidade)` | Tudo ou nada: retorna `true` ou `false` |
| `addGold(quantia, motivo)` | Negativo tira; `false` se não tiver o bastante |
| `teleport()` | **Ainda não existe**: o protocolo não tem mensagem para mover um jogador. Lança um erro |

### Mundo

| `hlmp.world` | |
|---|---|
| `time` | `{ hour, minute, second, weather, dayLengthSecs, players }` |
| `setTime(hora, minuto)` | O dia continua correndo a partir daí |
| `setWeather(clima)` | `"clear"`, `"cloudy"`, `"rain"`, `"storm"`, `"fog"` ou `"snow"` |
| `broadcast(texto)` | Aviso a todos. Retorna quantos receberam |
| `spawnEntity(def, { x, y, z }, { yaw, respawn })` | Cria uma criatura ou NPC de `content/`. Some ao morrer, a não ser com `respawn: true` |
| `entity(id)` | `null` se não existe |
| `removeEntity(id)` | Só as criadas por mods |

Uma entidade tem `id`, `def`, `kind` (`"creature"` ou `"npc"`), `name`, `level`, `health`, `maxHealth`, `alive`,
`position`, `exists` e `remove()`. As que um mod criou somem quando ele para.

### Guardar dados

`hlmp.storage.get(chave, padrão)`, `set(chave, valor)`, `delete(chave)` e `keys(prefixo)`. O valor é qualquer
JSON. Cada mod só vê o que é dele.

Fica no banco e sobrevive a reinícios. A gravação acontece até um segundo depois, então uma queda de energia pode
perder o último segundo. Não guarde dados pessoais: desinstalar o mod ou apagar uma conta não limpa esta tabela.

### Timers, registro e outros mods

| | |
|---|---|
| `setTimeout`, `setInterval`, `clearTimeout`, `clearInterval` | Mínimo de 50 ms |
| `hlmp.log(...)`, `.warn`, `.error`, `console.*` | Registro do servidor |
| `hlmp.emit(nome, ...args)` | Avisa os outros mods, que ouvem `"seu-id:nome"` |
| `hlmp.exports(nome, função ou valor)` | Publica para os outros mods |
| `hlmp.mod(id)` | O que outro mod publicou (`hlmp.mod("economia").saldo(player)`), ou `null` se não está ativo |
| `hlmp.id`, `hlmp.version`, `hlmp.config` | Do próprio manifesto |

Entre mods passam valores JSON, jogadores e entidades; funções não. Uma função publicada não pode ser `async`.
Se precisa do outro mod, declare-o em `dependencies`: ele carrega antes, e o seu para junto com ele.

### Limites

| | |
|---|---|
| Tempo | `time_limit_ms` por evento; esperar o servidor responder não conta (até 1 s) |
| Pedidos ao mundo | 500 de uma vez, depois 200 por segundo |
| Registro | 100 linhas de uma vez, depois 20 por segundo |
| Timers / comandos / eventos ouvidos / exports | 256 de cada |
| `hlmp.storage` | 1000 chaves de até 128 caracteres, 16 KiB por valor |
| Criaturas e NPCs | 500 ao mesmo tempo, somando todos os mods |
| Arquivos | 1000, 8 MB no total |

Um `async` que falhe dentro de um ouvinte, comando ou timer vai para o registro. Uma promessa solta, sem `await`
nem `.catch`, falha em silêncio.

## Recursos no formato `package.json`

Com `compat = true`, o servidor também lê pastas com `package.json` e bloco `mafiahub`, sem alterá-las. É uma
camada própria, escrita do zero, que cobre os nomes mais usados por scripts de servidor **simples**. Recursos que
dependem do cliente, de interface própria ou de partes do jogo que a HLMP não tem não vão funcionar.

> **Licença.** Vem desligada porque ler um formato não dá direito sobre o conteúdo. Muitos recursos publicados não
> têm licença aberta, e alguns só permitem o uso em outra plataforma. Verificar isso, recurso por recurso, é
> responsabilidade do dono do servidor. Este projeto não distribui, indica nem tem parceria com nenhum deles.

Esses recursos não declaram permissões, então não têm nenhuma até o dono liberar:

```toml
[mods]
compat = true

[mods.permissions]
nome-do-recurso = ["chat", "chat.filter"]
```

| Do manifesto | |
|---|---|
| `sharedScripts`, `serverScripts` (ou `server`) | Executados, nesta ordem |
| `resourceDependencies` | Texto ou `{ name, optional }`. A versão não é conferida |
| `exports` | Aviso se algum não for publicado |
| `clientScripts`, `client`, `files`, `clientFiles` | Ignorados, com aviso |

| Nome | O que cobre |
|---|---|
| `Events` | `on`, `once`, `off`, `emit` (entre recursos, só no servidor) |
| Eventos | `playerConnected`, `playerDisconnected` (e `playerConnect`, `playerDisconnect`), `playerDied`, `npcDied`, `chatMessage`, `chatCommand`, `resourceStart`, `resourceStop` |
| Jogador | `id`, `accountId`, `nickname`, `house`, `connected`, `health`, `maxHealth`, `position`, `sendChat`, `kick` |
| `PlayerManager` | `getAll`, `getById` |
| `World` | `hour`, `minute`, `second`, `weather`, `getPlayerCount`, `setTime`, `setWeather` |
| `Chat` | `sendToAll`, `sendToPlayer` |
| `Exports`, `Imports` | `register`, `get` |
| Outros | `ExecutionEnvironment`, `console`, timers, `require` de arquivos do próprio recurso |

Qualquer outro nome lança um erro com "não suportado pela camada de compatibilidade". Diferenças a conhecer:

- Quem ouve `chatMessage` passa a ser responsável por repassar a mensagem; por isso exige `chat.filter`.
- `setWeather` reconhece o clima por palavras do nome (`rain`, `storm`, `snow`...), e `World.weather` devolve os
  nossos nomes.
- `Events.emit` entrega depois que o evento atual termina.

## Convivência com mods do jogador

Os mods desta página rodam no servidor e não conflitam com nada no computador do jogador. Já os mods instalados no
jogo dele convivem com a `hlmp_mod.dll`. O que se sabe até aqui vem de pesquisa; **nada foi testado no jogo**:

| No jogo do jogador | O que esperar |
|---|---|
| `.pak` em `Phoenix\Content\Paks\~mods` | Sem conflito direto. Um que troque personagens, criaturas ou animações pode atrapalhar a sincronização |
| UE4SS (`dwmapi.dll` ao lado do executável) | Atenção: ele intercepta a mesma função da engine (`ProcessEvent`). Em geral os dois encadeiam; se o jogo fechar ao entrar, teste sem ele |
| Mods oficiais (CurseForge, `Documentos\Hogwarts Legacy\Mods`) | Mudam o conteúdo só para quem instalou: dois jogadores podem ver mundos diferentes |
| Blueprint Apparate | Sem DLL. Usa a tecla F8 e cria atores que os outros não veem |
| Outro cliente multiplayer | Incompatível: dois no mesmo jogo não funcionam |

Nada disso é verificado pelo servidor, que não confia no cliente de qualquer forma.
