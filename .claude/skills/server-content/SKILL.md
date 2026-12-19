---
name: server-content
description: Conteúdo do servidor em TOML (criaturas, NPCs, itens, feitiços e spawns em config/content e na pasta content/ do dono), sua validação, carga e uso no mundo. Use ao criar ou mudar um monstro, NPC, loja, item, feitiço ou ponto de surgimento, ao acrescentar um campo novo ao formato de conteúdo, ao escolher um archetype (classe do jogo) ou quando o servidor "não sobe por erro no conteúdo".
---

# Conteúdo do servidor (`content/`)

Referência dos campos para o dono: [config/content/README.md](../../../config/content/README.md) (fonte da verdade;
atualize-a junto). Decisão: [ADR 0010](../../../docs/adr/0010-saves-e-conteudo.md).

## Onde está

| O quê | Caminho |
|---|---|
| Exemplos versionados | `config/content/{criaturas,npcs,spawns,itens,feiticos}/*.toml` |
| Pasta do dono | `content_dir` do `server.toml` (padrão `content`, ao lado dele); todos os `.toml`, recursivo |
| Modelo (serde) | `crates/arcantia-server/src/content/model.rs` (`[[creature]]`, `[[npc]]`, `[[spawn]]`, `[[item]]`, `[[spell]]`) |
| Validação | `crates/arcantia-server/src/content/validate.rs` (testes em `content/tests.rs`) |
| Carga | `crates/arcantia-server/src/content/mod.rs` → `ContentPack` (validado antes de tudo em `Host::start`) |
| Uso | `world/entities.rs` (spawns, IA), `world/combat.rs` (feitiços, dano), `world/economy.rs` (lojas, saque), `world/progression.rs` (XP) |
| No cliente | `Welcome.spells`, `EntityInfo.archetype` (classe do jogo), catálogo de itens |

## Regras do formato

- `deny_unknown_fields`: campo desconhecido é erro (pega `helth = 10`).
- Ids `a-z`, `0-9`, `_`, até 64 (`content::validate::is_valid_id`); únicos por tipo; criaturas e NPCs dividem o espaço de ids.
- Unidades: **cm** e **segundos**. Posições até ±1.000.000.
- O servidor **não sobe** com erro; a mensagem diz arquivo, entrada e campo, em pt-BR.
- Item citado em `loot`/`shop` sem `[[item]]` vira item implícito com aviso no log.
- Limites que vão inteiros para o jogador: até 256 itens e 64 feitiços (cabem no `Welcome`).
- **Recarga:** o conteúdo é lido ao iniciar; mudou, reinicie o servidor (pelo painel: Parar/Iniciar). Criaturas
  criadas por mods usam as definições carregadas (`arcantia.world.spawnEntity`). Spawns também podem vir do mapa
  (`[[spawn]]` em `mapa/`, mesmo formato; skill `map-system`), publicados sem reiniciar.

## `archetype` e `effect`: classes do jogo

- `archetype` (criaturas, NPCs) é a classe com `_C` (`BP_Troll_Forest_C`); pessoas aceitam `Classe:Personagem`.
- `effect` (feitiços) é a classe nativa (`ConfringoSpellTool`). Não use `EpiskeySpellTool` (o jogo não deixa lançar).
- **Confirme no dump** antes de usar: `cargo run -p arcantia-sdk-gen -- find "BP_Wolf" --limit 200`,
  `cargo run -p arcantia-sdk-gen -- find "SpellTool"` (skill `sdk-dump`). Blueprint que não está no dump novo pode estar no
  antigo (`--headers sdk/headers`) e precisa ser confirmado no jogo.
- Nome errado: o servidor sobe, mas a criatura não aparece e o `mod.log` diz qual modelo faltou.

## Receita: campo novo no conteúdo

1. Campo em `content/model.rs` com `#[serde(default)]` quando opcional (arquivos antigos continuam válidos).
2. Regra em `content/validate.rs` + teste de aceitação e de rejeição em `content/tests.rs`.
3. Uso no mundo (`world/*`), sem IO e sem `Mutex`; se o cliente precisa saber, siga a skill
   `server-to-client-system` (protocolo, mod).
4. Exemplo em `config/content/...` e tabela em `config/content/README.md`.
5. Se o dono ajusta pelo painel, `crates/arcantia-host` (hoje o conteúdo é só por arquivo).
6. `cargo test -p arcantia-server` (e `-p arcantia-protocol` se mexeu em tipos do protocolo).
7. Seção 4 do [INSTRUCTIONS.md](../../../INSTRUCTIONS.md) (o manual do dono): campo na tabela do tipo, exemplo que
   valida e, se for o caso, tire de "Ainda não é possível" o que passou a existir.

## Testar com o jogo

`tools/dev-game/test-server.ps1 start` copia `config/content` para a pasta de teste. Para mexer só no teste, edite a
cópia em `%TEMP%\arcantia-teste\content` e reinicie (`stop` + `start`, sem `-Fresh`). Para achar uma posição: aba
Jogadores do painel (metros × 100) ou `hl.py "call Biped_Player K2_GetActorLocation"`.

## Checklist

- [ ] `deny_unknown_fields` preservado; campo novo opcional ou migração clara no README.
- [ ] Validação + testes de rejeição com mensagem em pt-BR.
- [ ] Classes do jogo conferidas no dump (e no jogo, se possível).
- [ ] `config/content/README.md` e exemplos atualizados.
- [ ] `INSTRUCTIONS.md` (seção 4) atualizado.
