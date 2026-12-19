# Tarefa: navegacao (origem, alcance e destino em todo sistema de teleporte/navegação)

Pedido do dono (resumo fiel): nos sistemas de teletransporte e de navegação em geral, deixar simples e explícito o
**local de onde o teletransporte é (origem)**, o **alcance** (como existe hoje) e a **posição para onde o jogador é
levado (destino)**. Isso entra nos sistemas e nas instruções (`INSTRUCTIONS.md`).

## Modelo único: origem → alcance → destino

| Sistema | Origem | Alcance | Destino |
|---|---|---|---|
| Teleporte (`[[teleport]]`) | `position` | `radius` | `destination` + `destination_yaw` (já existe) |
| Viagem rápida (`[[waypoint]]`) | `position` (marcador) | `discover_radius` (descobre) + alcance de uso | **novo**: `arrival` + `arrival_yaw` (opcional; padrão = `position`/`yaw`) |
| Renascer da zona (`[[zone]]`) | a área da zona | `radius`/`size` | `respawn` (já existe) |
| Nascimento do jogador (`[[player_spawn]]`) | — | — | `position` + `yaw` |
| Teleporte pelo painel/mod | — | — | posição informada |

## Entregas

1. `map/model.rs` (acréscimos compatíveis, `#[serde(default)]`): destino separado no waypoint e, se fizer sentido,
   alcance de uso explícito (hoje o servidor usa o maior entre 400 cm e `discover_radius`); comentários pt-BR dizendo
   origem/alcance/destino em cada campo.
2. Validação (`validate_map`): destino dentro de `WORLD_BOUND`; aviso claro quando o destino de um teleporte é igual à
   origem/está dentro do próprio raio (laço) ou ficou em `[0,0,0]` por esquecimento.
3. Mundo (`world/map/travel.rs` e afins): viagem rápida leva ao destino; teleporte idem; testes.
4. Editor (`arcantia-host/src/map_editor`): origem (círculo do alcance) e destino (alça + seta) para teleporte **e**
   waypoint; botões "origem = posição do jogador" e "destino = posição do jogador"; inspetor com os três grupos
   rotulados Origem / Alcance / Destino.
5. Docs e exemplo: `docs/map.md`, `config/mapa/exemplo.toml` e README de `config/mapa`, e a seção de navegação do
   `INSTRUCTIONS.md` (tabela acima, exemplos TOML, passo a passo no editor).
