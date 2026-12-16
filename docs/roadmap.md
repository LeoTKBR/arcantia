# Roadmap

Legenda: ✅ feito · 🔄 em andamento · ⏳ pendente. Atualize ao concluir etapas.

## Fase 0 — Fundação ✅

- ✅ Workspace Rust, lints, CI, regras do agente (`CLAUDE.md`)
- ✅ Protocolo v1 (controle + datagramas), validação compartilhada
- ✅ Transporte QUIC com TLS e fixação de certificado
- ✅ Servidor dedicado: handshake, status, entrar/sair, chat, snapshots, limites, senha, banidos
- ✅ Gerador de SDK (`sdk-gen`) + `hlmp-sdk` com layouts UE 4.27 e tipos selecionados
- ✅ Mod: ticket, cliente de rede, interpolação, loop de sincronização, `GameBridge`
- ✅ Mod (Windows): leitura de GObjects/FNamePool, busca por nome, `is_a`, hook de ProcessEvent
- ✅ Launcher: servidores, perfil, teste de conexão, ticket, iniciar jogo e injetar DLL
- ✅ `hlmp-bot` e teste e2e servidor↔mod sem o jogo

## Fase 1 — Validar no jogo real ⏳

Objetivo: `mod.log` mostra "engine localizada" e posições corretas do personagem.

- ⏳ Confirmar/ajustar assinaturas de GObjects e FNamePool (ou documentar RVAs via UE4SS)
- ⏳ Confirmar índice de `ProcessEvent` na vtable
- ⏳ Confirmar leitura de posição/rotação/velocidade do `Biped_Player`
- ⏳ Calibrar `JOG_SPEED`/`SPRINT_SPEED` e `MAX_PLAUSIBLE_SPEED` (vassoura/montarias)
- ⏳ Testar o hook de ProcessEvent (tarefa simples na game thread, ex.: log de `K2_GetActorLocation`)

## Fase 2 — Ver os outros jogadores ⏳

- ⏳ Escolher a classe do puppet (NPC estudante, clone do `BP_Biped_Player`...) e spawnar via
  `GameplayStatics` na game thread
- ⏳ Mover com `K2_SetActorLocationAndRotation` a partir do estado interpolado
- ⏳ Animação de locomoção a partir de velocidade/`MovementMode`
- ⏳ Destruir puppets na saída/desconexão e após trocas de mapa
- ⏳ Nome acima da cabeça

## Fase 3 — Interface dentro do jogo ⏳

- ⏳ Overlay (DX12): chat, lista de jogadores, estado da conexão
- ⏳ Tecla para abrir o chat e enviar mensagens
- ⏳ Notificações (entrou/saiu/kick)

## Fase 4 — Interação ⏳

- ⏳ Aparência (customização) e casa nos puppets
- ⏳ Feitiços: detectar cast local (hook de funções de spell) e reproduzir efeitos nos puppets
- ⏳ Vassoura/montarias, natação, emotes

## Fase 5 — Mundo compartilhado (difícil) ⏳

- ⏳ Hora do dia e clima sincronizados (servidor como autoridade)
- ⏳ Inimigos/NPCs com um cliente "host" de autoridade por região
- ⏳ Missões: decidir escopo (provavelmente fora)

## Infraestrutura (contínuo)

- ⏳ Reconexão automática no mod
- ⏳ Comandos de administração no servidor (kick, ban, aviso) via console/RCON
- ⏳ Lista pública de servidores (master server) no launcher
- ⏳ Empacotamento: instalador/zip com launcher + DLL, build do servidor para Linux
- ⏳ Migrar `ring` → `aws-lc-rs` (troca de chaves pós-quântica) quando o build no Windows for simples
- ⏳ Métricas do servidor (jogadores, banda, tick)
