# Tarefa: editor (editor e construtor do mapa no painel `arcantia-host`)

Aba **Mapa** no painel para o dono ter controle total do mapa do servidor. Lógica pura e testada em
`crates/arcantia-host/src/map_editor/` (sem egui); UI egui fina por cima, usando `arcantia-ui`. Contrato:
`crates/arcantia-server/src/map/{mod.rs,model.rs}` (`MapPack`, `editor_map`, `other_layers`, `with_editor`, `save`,
`parse`, `validate_map`) e `ServerHandle::{map, apply_map, export_native_map, live_view, teleport_player}`. Não edite
`crates/arcantia-server` (se faltar algo, peça no [quadro](../quadro.md)).

## Funcionalidades

1. Documento: abre `mundo.toml` (`editor_map`), mostra as outras camadas só leitura, indicador de não salvo, salvar,
   recarregar (confirmando).
2. Desfazer/refazer ilimitado (Ctrl+Z, Ctrl+Y, Ctrl+Shift+Z).
3. Canvas 2D de cima (X/Y em cm, mostrado em metros): pan, zoom no cursor, grade adaptativa, coordenadas do cursor,
   camadas liga/desliga por tipo (objetos, portas, baús, rótulos, teleportes com seta, waypoints, zonas, spawns,
   regras nativas, nascimento, nativos importados, jogadores e entidades ao vivo), ícones/cores e legenda.
4. Edição: seleção por clique/caixa/Shift/Ctrl, arrastar com snap, alças (yaw, raios, caixa da zona, destino do
   teleporte), Del, Ctrl+D, Ctrl+C/V no cursor, setas, criar por barra/menu com ids únicos, Z editável e "Z do jogador".
5. Inspetor com todos os campos de `model.rs` (porta com item-chave da lista do content, tabela de saque, cor RGBA,
   zona, spawn com criaturas/NPCs do content, regra nativa, nascimento).
6. Validação ao vivo (`validate_map`), problemas clicáveis, bloqueia publicar com erro.
7. Lista e busca por tipo/texto.
8. Publicar (`apply_map(pack.with_editor(&doc))`) sem travar a UI, com resultado/erros; "salvar e publicar".
9. Ao vivo (`live_view` ~2 Hz): jogadores e entidades; pegar posição do jogador; teleportar jogador para cá; seguir.
10. Importar do jogo (`export_native_map`): camada "nativos" com filtro, converter em objeto, regra nativa, waypoint,
    porta ou teleporte; progresso e erros.
11. Imagem de fundo local (escolhida pelo dono) com calibração por dois pontos, salva nas preferências locais do painel
    (nunca no repositório).
12. Medir distância. 13. Sugestões de archetype (lista curada conferida no dump + nativos importados).
14. `map_dir` nas Configurações (`settings.rs`). 15. `docs/painel.md` seção "Mapa" (fluxo, atalhos, importação).

## Testes

Desfazer/refazer, seleção por caixa, snap, tela↔mundo com zoom/pan, calibração, ids únicos, copiar/colar, conversão
nativo→regra/objeto, "sujo", salvar→ler→igual.

## Pronto

`cargo clippy -p arcantia-host --all-targets -- -D warnings` e `cargo test -p arcantia-host`.
