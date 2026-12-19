---
name: server-mods
description: Mods do servidor em JavaScript (QuickJS) instalados pelo dono: API arcantia, eventos, permissões, limites, arcantia.storage e a camada compatível de package.json. Use ao escrever ou corrigir um mod em config/mods ou mods/, ao acrescentar uma função, evento ou permissão à API (crates/arcantia-server/src/mods, js/api.js, js/compat.js), ao mexer na aba Mods do painel, ou quando pedirem para "portar um recurso de outra plataforma".
---

# Mods do servidor (JavaScript)

Guia do autor e da API: [docs/mods.md](../../../docs/mods.md) (atualize junto). Decisões:
[ADR 0015](../../../docs/adr/0015-mods-do-servidor.md). Exemplos: `config/mods/boas-vindas` (formato ARCANTIA) e
`config/mods/exemplo-compativel` (`package.json`, só com `compat = true`).

## Arquitetura (não quebre)

| Peça | Caminho | Papel |
|---|---|---|
| Manifesto e ordem | `src/mods/manifest.rs` | `mod.toml` (id = nome da pasta, `api`, `main`, `dependencies`, `permissions`, `[config]`) e `package.json` |
| Permissões | `src/mods/permissions.rs` | `Permission` (`chat`, `chat.filter`, `commands`, `world`, `items`, `npcs`, `players.kick`, `storage`, `map`) + teto do dono em `[mods.permissions]` |
| Motor | `src/mods/engine.rs` | um runtime QuickJS por mod, limite de tempo (`time_limit_ms`) e memória (`memory_mb`) |
| Thread dos mods | `src/mods/manager.rs` | eventos → `dispatch`; operações de `rawHost` (`world_request`, `storage_request`...) |
| API JS | `src/mods/js/api.js` | objeto `arcantia`; a única saída é `rawHost(op, json)` (via `host(op, args)`) |
| Camada compatível | `src/mods/js/compat.js` | nomes do formato `package.json` sobre a API `arcantia`, **escrita do zero** |
| Lado do mundo | `src/world/mods.rs` | `ModEvent` (mundo → mods, `try_send`), `ModAction`/`ModReply` (pedido → resposta) conferidos em `World::mod_action` |
| Armazenamento | `src/mods/storage.rs`, `db/mods.rs`, migração `0013_mods.sql` | `arcantia.storage` com cópia em memória e gravação em fila |
| Painel | `crates/arcantia-host/src/mods.rs` | aba Mods: estado, erros, ligar/desligar, recarregar |
| Testes | `crates/arcantia-server/tests/mods.rs` + `#[cfg(test)]` em `mods/` | |

Regras: o mundo **nunca espera** um mod (eventos por `try_send`; só o chat espera até 0,5 s se alguém ouve `chat`).
Pedidos dos mods entram como `WorldCmd::Mod` e são **conferidos como entrada de fora** (limites, itens e criaturas que
existem, texto com as regras do chat, fila de saída com folga). Um mod com erro é suspenso; servidor e outros mods
seguem.

## Receita: função nova na API

Exemplo real para copiar: `player.teleport(x, y, z)` / `arcantia.map.teleport(...)` (mapa v6): `api.js` chama
`host("map.teleport", ...)` → `manager.rs` mapeia para `(Some(Permission::Map), ModAction::Teleport { .. })` →
`world/mods.rs` confere e teleporta.

1. **`js/api.js`**: o método chama `host("<area>.<operação>", { ... })`. Nada de regra aqui: permissões e
   limites são conferidos do lado Rust.
2. **`mods/manager.rs`**, `world_request`: `"<area>.<operação>" => (Some(Permission::X), ModAction::<Ação> { .. })`. Ler é
   livre (`None`); mudar algo ou falar com jogador exige permissão. Permissão nova = variante em `Permission`
   (`ALL`, `as_str`, `description` em pt-BR) e tabela em `docs/mods.md`.
3. **`world/mods.rs`**: variante no **`ModAction`** e braço em `World::mod_action` que **confere** tudo (jogador online,
   posição finita, limites) e devolve `ModReply` ou erro em pt-BR. Para efeito no cliente, reuse o comando do mundo
   (o v6 já tem `TeleportPlayer` → `ServerMessage::Teleported`); se não existir, skill `server-to-client-system`.
4. **Eventos novos**: variante em `ModEvent`, envio com `try_send` no ponto certo do mundo, `dispatch` no
   `manager.rs` e documentação em `docs/mods.md`.
5. **Testes**: caso em `tests/mods.rs` (mod de teste chamando a função: com permissão funciona, sem permissão lança
   o erro que diz qual falta) e teste unitário do `mod_action`.
6. **Docs**: tabela de `docs/mods.md` (função, permissão, exemplo) e seção 6 do
   [INSTRUCTIONS.md](../../../INSTRUCTIONS.md) (o manual do dono: API por grupo, eventos, permissões e, se mudou o que
   um mod pode fazer com outro, "mods de mods"; tire de "Ainda não é possível" o que passou a existir).
7. Camada compatível só se o nome existir no formato `package.json`: implemente em `compat.js` sobre a API `arcantia`.

## O que um mod nunca ganha

- Disco, rede, processos, `fetch`, `fs`, `process`, pacotes npm, `import` (só `require` de arquivos do próprio mod).
- **IP, e-mail, senha ou token** de ninguém (os `PlayerView` não têm esses campos; não acrescente).
- Esperar o mundo por mais de 1 s ou travar o tick.

## Licença e terceiros (regra absoluta)

A camada `compat.js` é **escrita do zero**. **Nunca** copie código, comentários, tipagens (`.d.ts`) ou exemplos de
terceiros, nem ponha recursos deles no repositório (`config/mods` só tem exemplos nossos). Distribuir ou recomendar
recursos de outras plataformas fica fora do projeto: a licença de cada um é responsabilidade de quem instala. Ao
"portar" algo, reescreva a ideia com a API `arcantia`, sem colar o original.

## Testar

```bash
cargo test -p arcantia-server mods                 # unidade + tests/mods.rs
powershell -NoProfile -ExecutionPolicy Bypass -File tools/dev-game/test-server.ps1 start -Fresh -Mods
```

No painel (`cargo run -p arcantia-host -- --config <server.toml>`), aba Mods: estado, permissões, último erro, recarregar.

## Checklist

- [ ] `api.js` + `manager.rs` (permissão) + `ModAction` conferido + `docs/mods.md` + `INSTRUCTIONS.md` (seção 6).
- [ ] Nenhum dado pessoal exposto; nenhum código de terceiros.
- [ ] Teste com e sem permissão; fmt, clippy e `cargo test -p arcantia-server`.
