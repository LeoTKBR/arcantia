# Tarefa: desempenho (fluidez de jogadores, NPCs e criaturas)

Pedido do dono: validar a estrutura e a eficiência para que jogadores, NPCs e monstros andem normalmente, com boa
resposta e fluidez. Skill `performance`.

## Entregas

1. **Auditoria escrita** da cadeia: captura local → envio (taxa, quantização) → servidor (validação, tick, área de
   interesse, datagramas ≤ ~1200 bytes, prioridade quando há muitos) → cliente (buffer, atraso, extrapolação, yaw,
   animação, ritmo na game thread); IA de criaturas/NPCs (passo, suavidade, cerco, frequência de decisão).
2. **Melhorias medidas e testadas** (lógica pura): interpolação no tempo do tick do servidor com Hermite, atraso
   adaptativo (`sync/playout.rs`), extrapolação limitada com fusão, yaw pelo menor ângulo, velocidade de animação
   coerente, snap imediato em teleporte real (`interp.reset_to`, ligado ao `ServerMessage::Teleported` pelo agente
   mod-mapa), steering da IA com aceleração/giro limitados e decisão a 2–5 Hz, fim do pisca andar↔parar, espaçamento
   entre criaturas do bando, `world/replication.rs` (parados 1×/s, entidades priorizadas por distância com rodízio,
   buffers reaproveitados) ligado ao tick, busca de vizinhos mais barata em `interest.rs`.
3. **Medições**: `sync/netsim.rs` (perda/jitter, erro e jerk antes→depois), relatório de movimento da IA, teste de
   carga com servidor de console (banco em memória, 127.0.0.1:17950) e `tools/arcantia-bot` com 50, 200 e 500 bots:
   tempo de tick, CPU, tamanho de datagrama, taxa por jogador. Repetir e informar a variação (outros agentes compilam).
4. **Docs**: `docs/desempenho.md` (cadeia e parâmetros, tabela antes/depois, como reproduzir, o que depende do jogo),
   ajustes em `docs/mod-runtime.md` e `docs/architecture.md`.

## Pronto

`cargo clippy -p arcantia-mod -p arcantia-server -p arcantia-bot --all-targets -- -D warnings` (mod também com
`--features arcantia-mod/dev-console`) e `cargo test -p arcantia-mod -p arcantia-server`.
