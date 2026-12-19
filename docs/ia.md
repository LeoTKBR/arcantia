# Guia para agentes de IA

Como uma IA (Claude Code ou outra) deve trabalhar no ARCANTIA: onde estão as regras, qual receita seguir para cada tipo
de tarefa, como provar que terminou e quais erros já custaram caro. As regras obrigatórias estão no
[CLAUDE.md](../CLAUDE.md) da raiz; este guia não as repete, só organiza o caminho.

## 1. Visão geral em um minuto

- Três peças: **servidor** (autoridade, `crates/arcantia-server` + painel `crates/arcantia-host`), **launcher**
  (`crates/arcantia-launcher`) e **mod** (DLL injetada no jogo, `crates/arcantia-mod`). Todas falam o
  **protocolo** (`crates/arcantia-protocol`) sobre QUIC (`crates/arcantia-net`).
- O jogo é single-player e não tem replicação: **o servidor decide, o mod aplica e relata**. Conta, personagem,
  posição, XP, dano, abate, mapa e regras vêm do servidor; o mod nunca decide progresso.
- **Mundo público único** (sem salas nem "lobby"), pensado para 1000+ jogadores: tudo por tick passa pela área de
  interesse e respeita as filas de saída.
- Trabalho direto na `main`, sem CI: tudo se valida localmente antes do commit.

## 2. Onde estão as regras

| Arquivo | Para quê |
|---|---|
| [CLAUDE.md](../CLAUDE.md) | regras gerais, mapa do repositório, comandos, definição de pronto, skills e hooks |
| [crates/arcantia-server/CLAUDE.md](../crates/arcantia-server/CLAUDE.md) | ator do mundo, escala, mods, configuração |
| [crates/arcantia-host/CLAUDE.md](../crates/arcantia-host/CLAUDE.md) | painel: interface que não bloqueia, editor de mapa |
| [crates/arcantia-protocol/CLAUDE.md](../crates/arcantia-protocol/CLAUDE.md) | compatibilidade do postcard, versão, tamanhos |
| [crates/arcantia-mod/CLAUDE.md](../crates/arcantia-mod/CLAUDE.md) | camadas, `unsafe`, game thread, nunca destruir nativos |
| [sdk/CLAUDE.md](../sdk/CLAUDE.md) | dumps e headers (somente leitura) |
| `.claude/skills/<nome>/SKILL.md` | receitas passo a passo por tipo de tarefa (abaixo) |
| [.claude/hooks/README.md](../.claude/hooks/README.md) | o que os hooks bloqueiam ou lembram, e os testes deles |
| [tools/dev-game/README.md](../tools/dev-game/README.md) | scripts para testar no jogo real |
| [.claude/coordenacao/](../.claude/coordenacao/README.md) | agentes em paralelo: regras, quadro (áreas, donos, pastas, portas) e tarefas |

Documentação técnica: [architecture.md](architecture.md), [protocol.md](protocol.md), [map.md](map.md),
[painel.md](painel.md), [mods.md](mods.md), [mod-runtime.md](mod-runtime.md), [sdk.md](sdk.md),
[desempenho.md](desempenho.md), [development.md](development.md), [roadmap.md](roadmap.md) e as decisões em
[adr/](adr/).

## 3. Qual skill usar

Leia a skill **antes** de editar. Tarefas grandes costumam usar mais de uma.

| Quero... | Skill |
|---|---|
| que o servidor decida algo novo e o jogo mostre (porta, efeito, evento, regra) | `server-to-client-system` (e depois `protocol-change` e `client-mod`) |
| chamar uma função nova do jogo, esconder/mostrar ator, mexer no HUD, travas, bonecos | `client-mod` + `sdk-dump` |
| achar uma classe, campo ou função do jogo | `sdk-dump` |
| mudar mensagens, datagramas ou a versão do protocolo | `protocol-change` |
| objetos, teleportes, zonas, regras nativas, editor de mapa no painel | `map-system` |
| criatura, NPC, item, feitiço, spawn | `server-content` |
| função nova para os scripts do dono (`arcantia.*`) | `server-mods` |
| tabela, coluna, dado persistido | `server-db` |
| algo que roda por tick ou por jogador | `performance` |
| provar que funciona no jogo | `game-testing` |
| gerar pacote, mexer em `build.bat`/`build.sh`/`packaging/` | `release-build` |
| usar qualquer chave ou token | `env-secrets` |
| dividir um trabalho grande entre vários agentes e juntar no fim | `parallel-agents` |

### Fluxo típico: sistema novo servidor → cliente

1. Modelo e regra no servidor (`world/`, comando novo no ator), com testes puros.
2. Mensagem nova **no final** do enum (`protocol-change`); subir `PROTOCOL_VERSION` se quebrar compatibilidade.
3. Envio respeitando área de interesse e lotes (`performance`).
4. No mod: `runtime` recebe → `sync/` decide (puro, testado com `GameBridge` falso) → método novo no
   `GameBridge` → `game/ue_bridge/` chama o jogo por nome (`client-mod`, `sdk-dump`).
5. Painel/config se o dono precisa controlar (`server.example.toml` + validação + `arcantia-host/src/settings.rs`).
6. Docs (`protocol.md`, `mod-runtime.md`, o doc do sistema) e testes dos crates afetados.
7. [INSTRUCTIONS.md](../INSTRUCTIONS.md) (o manual de quem cria para o próprio servidor) com o que o dono passou a
   poder criar ou customizar.
8. Jogo real (`game-testing`) ou a frase "compila, mas não foi validado no jogo".

## 4. Como validar

1. `cargo fmt --all`.
2. `cargo clippy -p <crate> --all-targets -- -D warnings` em cada crate alterado.
3. `cargo test -p <crate>` nos alterados e nos que dependem do que mudou (protocolo e `arcantia-net` afetam quase
   todos; `arcantia-server` afeta `arcantia-host`).
4. `cargo sdk-check` se mexeu em `sdk/bindings.toml` ou em `tools/sdk-gen`.
5. Servidor sem o jogo: `arcantia-bot` contra um servidor local (skill `performance`).
6. Mod: jogo real com servidor de teste próprio e banco em memória, saves com backup (skill `game-testing`).
   Só abra o jogo quando o dono pedir.
7. Mudou o que o dono do servidor pode criar ou customizar (conteúdo, mapa, `server.toml`, painel, API `arcantia.*`,
   mensagem servidor→cliente)? Atualize o [INSTRUCTIONS.md](../INSTRUCTIONS.md): seção do sistema com exemplo que
   valida, tabela "Quero fazer X" e "Ainda não é possível". Regra permanente (definição de pronto do `CLAUDE.md`).
8. No relatório, diga exatamente o que foi e o que não foi validado.

Os hooks ajudam, mas não substituem isso: o `check-done` só confere, ao encerrar, a formatação dos `.rs` que a
própria sessão editou.

## 5. Erros que já aconteceram (não repita)

**No jogo**

- **Destruir atores nativos** (e desligar o `DynamicObjectManager`) travou a tela de carregamento da viagem rápida.
  Esconda ou deixe atravessável; nunca destrua. (commit 7bf548f, `mod-runtime.md`)
- `Tier4_Actor` (figurantes, alunos sentados) ignora `SetActorHiddenInGame`: esconda a malha raiz. (057ef1e)
- `SpellTool.OnCastSpell` existe no dump mas o jogo nunca chama; o lançamento vem de
  `WandTool.OnActiveSpellToolChanged`. Função existir no dump não prova que é usada: confira com `trace`.
- `NewGame` devolve `true` sem viajar; ter `Biped_Player` não quer dizer estar no mundo.
- Abrir o criador de personagem antes de a tela de título ficar pronta trava o jogo.
- Episkey não é lançável pelo jogador (o conteúdo de exemplo usa Reparo). (cd0d56a)
- Os endereços `@ game+0x...` do dump não são confiáveis: funções sempre por **nome** em runtime.
- Arquivos locais do mod/launcher ficam em `%LOCALAPPDATA%\arcantia\data` (um caminho errado já foi corrigido em 4ad63d7).
- Lista completa das lições do mod, com as fontes: skill `client-mod`.

**No repositório**

- Chamar o canal de contas de "lobby": o mundo é público e único; o canal TCP é o **portal de contas**. As
  migrações 0002 e 0005 ainda usam o nome antigo nos comentários e **não** podem ser corrigidas (checksum).
- Editar migração aplicada impede o servidor do dono de iniciar. Sempre arquivo novo (o hook bloqueia).
- CI: o GitHub Actions foi removido a pedido do dono (b7240e8). Não crie workflows (o hook bloqueia).
- Branches, pull requests e issues não são usados: tudo vai para a `main`.
- `ControlRecv::recv` dentro de `tokio::select!` perde mensagens (não é cancel-safe): use `spawn_reader()`.
- Mandar listas inteiras de uma vez (jogadores, entidades, objetos) estoura a fila de saída com 1000+ jogadores:
  lotes pequenos, área de interesse.
- Testar o que não mudou, ou testar getter e constante, só deixa a suíte lenta: teste comportamento novo.

**Com o ambiente**

- Matar processos pelo nome (`taskkill /IM`, `Stop-Process -Name`) pode fechar o jogo ou o servidor de outra
  pessoa/agente: use o PID que você mesmo iniciou (os scripts de `tools/dev-game` fazem isso).
- Agentes em worktree: o trabalho fica escondido dos outros e o subagente não pode ser retomado quando o worktree
  some. Todos na raiz (seção 6).
- Testar no jogo sem backup dos saves arrisca o progresso do dono: `saves.py backup` antes, sempre.
- Ler ou imprimir `.env` ou `keys/` expõe segredos num repositório público: use os wrappers de `tools/secrets`.
- Caminho do jogo fixo no código quebra na máquina de outra pessoa: o launcher procura ou pergunta.

## 6. Agentes em paralelo

Quando vários agentes trabalham ao mesmo tempo, todos ficam **na raiz** do repositório, na `main`, e compartilham o
mesmo diretório. Regras: [.claude/coordenacao/README.md](../.claude/coordenacao/README.md); receita do coordenador:
skill `parallel-agents`; resumo no [CLAUDE.md](../CLAUDE.md#agentes-em-paralelo).

| Quem | Faz | Não faz |
|---|---|---|
| Coordenador (sessão principal) | escreve contratos e o commit-base; divide em áreas no [quadro](../.claude/coordenacao/quadro.md); escreve `.claude/coordenacao/tarefas/<area>.md`; lança os agentes **sem** `isolation: "worktree"`; junta; roda a definição de pronto; commits por área na `main` e push | editar a área de um agente enquanto ele trabalha |
| Agente de área | lê README, quadro e a sua tarefa; edita só os arquivos da área; compila em `CARGO_TARGET_DIR=E:/arcantia-targets/ag-<area>` com `CARGO_BUILD_JOBS=2`; servidor de teste na porta da área (`test-server.ps1 -Port <porta>`), encerrado pelo PID; `rustfmt` só nos seus arquivos; atualiza a sua seção do quadro; relatório final | commit, push, `git stash`/`reset --hard`/`checkout -- <arq>`/`restore`/`clean`/`worktree`, `cargo fmt --all`, consertar arquivo de outra área |

O que os hooks fazem por isso: o `guard` bloqueia os comandos git que apagam ou escondem trabalho de outros e agente em
worktree; o `remind` e o `check-done` separam o estado por agente (`agent_id`), então o arquivo pela metade de um agente
nunca trava a parada de outro ([.claude/hooks/README.md](../.claude/hooks/README.md)).

Lição: subagente lançado em worktree **não pode ser retomado** depois que o worktree some; na raiz, o que ele escreveu
fica no disco e pode ser continuado.

## 7. Quando estiver em dúvida

- Não invente nomes de classes, campos, offsets ou funções: confira no dump (`sdk-dump`).
- Não contorne um hook: ele existe por causa de um erro real. Mude a abordagem ou explique ao dono.
- Se a tarefa pede algo que só o dono pode dar (testar no jogo, credencial, decisão de produto), faça o resto e
  diga claramente o que ficou pendente.
