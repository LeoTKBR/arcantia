# Exemplos de mods

| Pasta | Formato |
|---|---|
| `boas-vindas` | Da ARCANTIA (`mod.toml` + `arcantia`): saudação, `/online`, `/hora` e `/visitas` |
| `exemplo-compativel` | `package.json` com bloco `mafiahub`, lido pela camada de compatibilidade |

Copie a pasta de um deles para `mods/`, ao lado do `server.toml`, e recarregue pela aba **Mods** do painel
(ou reinicie o servidor). O segundo precisa de `compat = true` em `[mods]`.

Guia do autor, API e permissões: [docs/mods.md](../../docs/mods.md).
