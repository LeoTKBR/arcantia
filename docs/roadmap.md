# Roadmap

Legenda: ✅ feito e testado · 🧪 implementado e compilando, **falta validar no jogo real** (ou no GitHub
Actions) · ⏳ pendente. Atualize ao concluir etapas.
As fases 1, 5, 6 e Infraestrutura são **milestones** no GitHub (todos fechados); o número entre parênteses é
a issue. As fases 2 a 4 não têm issues: só podem ser concluídas validando no jogo real, e serão abertas
quando houver como testar.

> O jogo não estava instalado na máquina de desenvolvimento: tudo que toca a engine está 🧪. O roteiro de
> validação no jogo (10 passos, com o relatório `logs/verificacao.toml`) está em
> [mod-runtime.md](mod-runtime.md).

## Fase 0 — Fundação ✅

- ✅ Workspace Rust, lints, regras do agente (`CLAUDE.md`)
- ✅ Protocolo (controle + datagramas), validação compartilhada
- ✅ Transporte QUIC com TLS e fixação de certificado
- ✅ Gerador de SDK (`sdk-gen`) + `hlmp-sdk` com layouts UE 4.27 e tipos selecionados
- ✅ Mod: ticket, cliente de rede, interpolação, loop de sincronização, `GameBridge`
- ✅ Mod (Windows): GObjects/FNamePool, busca por nome, `is_a`, hook de ProcessEvent
- ✅ `hlmp-bot` e teste e2e servidor↔mod sem o jogo

## Fase 1 — Servidor público, contas e banco ✅

- ✅ Servidor como fonte de verdade: contas, personagem e visual no banco (ADR 0005)
- ✅ Portal de contas TCP: status, cadastro, login, criação de personagem (ADR 0006)
- ✅ MySQL gerenciado pelo servidor, com migrações numeradas (ADR 0007)
- ✅ Troca de chaves pós-quântica, Argon2id, tokens com hash, IPs cifrados (ADR 0008)
- ✅ Mundo público único (1000 jogadores por padrão), área de interesse (ADR 0009)
- ✅ Modos PvP (Sem PvP, PvP, PvP Enforced), XP e nível, registro de abates
- ✅ Chat global gravado no banco e no log, com histórico ao entrar e limite de envio
- ✅ Rates de experiência, saque e spawn; curva de níveis e XP por diferença no PvP Enforced
- ✅ Saves ao entrar, sair, desligar, manual e autosave configurável (padrão 1 h) (ADR 0010)
- ✅ Conteúdo em TOML: criaturas personalizadas, NPCs e spawns, com validação (ADR 0010)
- ✅ Como chegar no servidor: UPnP, NAT-PMP e PCP, porta única, IP público, CGNAT, VPNs, túneis e IPv6, com
  passo a passo no painel (ADR 0014). Abertura por UPnP e NAT-PMP testada contra roteadores simulados;
  PCP e roteadores reais ainda não
- ✅ Painel do servidor (`hlmp-host`) e launcher com tema bruxo e artes do Pixellab
- ✅ `build.bat` → `builds/launcher` e `builds/server` (com MySQL e configuração)
- ✅ Launcher: detecção Steam/Epic, abre pela loja, injeta, acompanha o status do mod
- 🧪 Mod: bootstrap (menu → mundo), aplicar/capturar visual por reflexão

## Fase 2 — Validar no jogo real 🧪

Objetivo: entrar pelo launcher e cair no mundo com o personagem do servidor; `mod.log` sem erros.
O mod já traz o **autoteste** que gera `logs/verificacao.toml` com tudo o que estas issues pedem conferir.

- 🧪 Confirmar assinaturas de GObjects e FNamePool — autoteste conta as ocorrências e sugere `verified_on`
- 🧪 Confirmar o índice de `ProcessEvent` na vtable — conferido em 16 classes + ida e volta na game thread
- 🧪 Validar o bootstrap `NewGame`/`ContinueGame`
- 🧪 Validar captura e aplicação do visual
- 🧪 Validar teleporte e leitura de estado — `K2_GetActorLocation` comparado com a memória
- 🧪 Calibrar velocidades — limiares configuráveis em `mod.toml` + log de calibração
- 🧪 Forçar a casa do servidor (`HouseIDOverride` via `GetHouseIDNameFromID`)
- 🧪 Reduzir a dependência do save local (`SaveManager.AddBlockRequest`)

## Fase 3 — Ver os outros jogadores 🧪

- 🧪 Bonecos remotos (`BP_Student_C`, IA desligada) criados na game thread
- 🧪 Movimento a partir do estado interpolado
- 🧪 Animação de locomoção (velocidade + modo de movimento)
- 🧪 Visual do servidor nos bonecos
- 🧪 Destruição na saída, desconexão e troca de mapa
- 🧪 Nome acima da cabeça

## Fase 4 — HUD dentro do jogo 🧪

- 🧪 HUD (chat, jogadores, conexão, vida, XP, inventário, loja) desenhado no canvas do próprio jogo
  (`ReceiveDrawHUD`); o overlay DX12 foi avaliado e descartado — ver mod-runtime.md
- 🧪 Tecla para abrir o chat e enviar mensagens
- 🧪 Notificações: entrou/saiu/expulso, XP, nível, dano, morte, saque, compras, clima

## Fase 5 — Combate e PvP ✅ servidor · 🧪 mod

- ✅ Vida e dano autoritativos no servidor (resistências, nível, regeneração) (#18)
- ✅ Servidor valida feitiços (existe, nível, recarga, alcance, PvP) · 🧪 relato pelo mod (`OnCastSpell`) (#19)
- ✅ Abates reais → `World::player_killed` nos 3 modos de PvP (#20)
- ✅ Reaparecimento com proteção · 🧪 teleporte do personagem local (#21)
- 🧪 Efeitos dos feitiços nos bonecos (`SpawnFX`, só visual)

## Fase 6 — Mundo compartilhado: criaturas e NPCs ✅ servidor · 🧪 mod

- ✅ Spawns do `content/` no mundo (corpo, reaparecimento, leash) (#23)
- ✅ IA no servidor: perseguição, ataque, habilidades, retorno (grade espacial) (#24)
- ✅ Réplica por área de interesse (lotes + datagramas) · 🧪 representação no jogo
- ✅ Saque, ouro e XP por criatura; lojas com estoque; inventário no banco (migração 0009) (#26)
- ✅ Hora do dia e clima no servidor · 🧪 aplicados no jogo (`Scheduler`, `WeatherMasterComponent`) (#27)

## Infraestrutura

- ✅ Reconexão automática no mod (backoff, mesmo token, reconciliação) (#28)
- ✅ Painel: banir/desbanir, aviso global, convites de uso único (migração 0010), `invite_only` (#29)
- ✅ Lista de jogadores do painel virtualizada, com busca e ordenação (#30)
- ✅ Servidor para Linux: `build.sh`, tarball, serviço systemd, job no CI (#31)
- 🧪 Releases no GitHub (`release.yml`, rascunho com os zips/tarball) — pronto, ainda não executado (#32)
- ✅ `build.bat` validado em cache limpo: SHA-256 do MySQL, sem internet, disco cheio, sem cargo (#33)
- ✅ Métricas locais no painel: jogadores, tick, datagramas/mensagens, entidades (#34)
- ✅ Certificado ML-DSA-65 opcional (`tls_signature = "ml-dsa-65"`) (ADR 0012) (#35)
- ✅ Mods do servidor em JavaScript: API `hlmp`, permissões, limites, armazenamento (migração 0013), leitor de
  `package.json`, aba no painel ([mods.md](mods.md), ADR 0015)

## Próximos passos (sem issue ainda)

- ⏳ Executar o roteiro de validação no jogo real e corrigir o que o `verificacao.toml` apontar
- ⏳ Mods: teleporte (mensagem nova no protocolo), scripts no cliente, papel de moderador pelo painel
- ⏳ Comandos de administração também pelo console (`hlmp-server` sem painel)
- ⏳ Lista pública de servidores no launcher (opcional, sem telemetria)
- ⏳ Linha de visão/terreno no servidor (hoje alcance só por distância; criaturas andam em linha reta)
- ⏳ Persistir vida/recargas entre sessões e repor estoque das lojas sem reiniciar
- ⏳ Teste de carga com 1000 jogadores (`hlmp-bot` em massa)
- ⏳ `mysqld` órfão no Linux se o servidor morrer com `kill -9` (documentado no LEIA-ME)
