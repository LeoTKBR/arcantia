# Roadmap

Legenda: ✅ feito e testado (o que toca o jogo, **no jogo real**) · 🧪 implementado e compilando, falta validar no
jogo · ⏳ pendente. Atualize ao concluir etapas. O que foi provado no jogo, e como repetir, está em
[mod-runtime.md](mod-runtime.md#o-que-já-foi-provado-no-jogo).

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
- ✅ Mod: entrada direta no mundo, aplicar/capturar visual por reflexão

## Fase 2 — Entrar no jogo real ✅

- ✅ Assinaturas de GObjects, FNamePool, ProcessEvent e thread do jogo conferidas no executável
- ✅ Launcher → mundo do servidor sem vídeos, introdução nem menu, com e sem save no computador
- ✅ Conta nova: criador de personagem do jogo → visual gravado no servidor → mundo
- ✅ Nome, casa, visual e posição do servidor; save local bloqueado durante a sessão
- ✅ SDK regenerado do jogo atual (`sdk/headers-1613387`)
- 🧪 Calibrar velocidades — limiares configuráveis em `mod.toml` + log de calibração

## Fase 3 — Ver os outros jogadores ✅

- ✅ Bonecos remotos (`BP_Student_C`, IA desligada) com visual, movimento, animação e nome
- ✅ Derrota (o corpo cai), reaparecimento, saída e desconexão
- 🧪 Troca de mapa e viagem rápida com bonecos à vista

## Fase 4 — HUD dentro do jogo ✅

- ✅ HUD, chat e avisos no canvas do próprio jogo (`ReceiveDrawHUD`); o overlay DX12 foi avaliado e descartado
- 🧪 Inventário (`F3`) e loja (`F4`) na tela

## Fase 5 — Combate e PvP ✅

- ✅ Vida e dano autoritativos no servidor (resistências, nível, regeneração) (#18)
- ✅ Servidor valida feitiços (existe, nível, recarga, alcance, PvP) · ✅ relato pelo mod (#19)
- ✅ Abates reais → `World::player_killed` nos 3 modos de PvP (#20)
- ✅ Reaparecimento com proteção e teleporte do personagem local (#21)
- ✅ Travas e feitiços do jogo liberados pelo servidor (`[gameplay] game_unlocks` + nível), com padrões (`FT_OL_*`)
- ✅ Mundo sem a população do modo história: só entidades do servidor e vendedores atravessáveis
- ✅ HUD visual: fontes grandes em negrito, painéis com moldura, barras de vida e nomes sobre a cabeça
- 🧪 Efeitos dos feitiços nos bonecos (`SpawnFX`, só visual); duelo entre duas pessoas reais; ataque básico

## Fase 6 — Mundo compartilhado: criaturas e NPCs ✅

- ✅ Spawns do `content/` no mundo (corpo, reaparecimento, leash) (#23)
- ✅ IA no servidor: perseguição, ataque, habilidades, retorno (grade espacial) (#24)
- ✅ Réplica por área de interesse (lotes + datagramas) · ✅ representação no jogo (modelo, chão, animação, vida e derrota)
- ✅ Saque, ouro e XP por criatura; lojas com estoque; inventário no banco (migração 0009) (#26)
- ✅ Hora do dia e clima no servidor · ✅ aplicados no jogo (`Scheduler`, `WeatherMasterComponent`) (#27)

## Infraestrutura

- ✅ Reconexão automática no mod (backoff, mesmo token, reconciliação) (#28)
- ✅ Painel: banir/desbanir, aviso global, convites de uso único (migração 0010), `invite_only` (#29)
- ✅ Lista de jogadores do painel virtualizada, com busca e ordenação (#30)
- ✅ Servidor para Linux: `build.sh`, tarball, serviço systemd (#31)
- ✅ `build.bat` validado em cache limpo: SHA-256 do MySQL, sem internet, disco cheio, sem cargo (#33)
- ✅ Métricas locais no painel: jogadores, tick, datagramas/mensagens, entidades (#34)
- ✅ Certificado ML-DSA-65 opcional (`tls_signature = "ml-dsa-65"`) (ADR 0012) (#35)
- ✅ Mods do servidor em JavaScript: API `hlmp`, permissões, limites, armazenamento (migração 0013), leitor de
  `package.json`, aba no painel ([mods.md](mods.md), ADR 0015)

## Próximos passos (sem issue ainda)

- ⏳ Conferir no jogo os itens 🧪 acima, de preferência com duas pessoas
- ⏳ Mods: teleporte (mensagem nova no protocolo), scripts no cliente, papel de moderador pelo painel
- ⏳ Comandos de administração também pelo console (`hlmp-server` sem painel)
- ⏳ Lista pública de servidores no launcher (opcional, sem telemetria)
- ⏳ Linha de visão/terreno no servidor (hoje alcance só por distância; criaturas andam em linha reta)
- ⏳ Persistir vida/recargas entre sessões e repor estoque das lojas sem reiniciar
- ⏳ Teste de carga com 1000 jogadores (`hlmp-bot` em massa)
- ⏳ `mysqld` órfão no Linux se o servidor morrer com `kill -9` (documentado no LEIA-ME)
