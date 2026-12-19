---
name: parallel-agents
description: Como a sessão COORDENADORA divide um trabalho grande entre vários agentes de IA que trabalham ao mesmo tempo na raiz do ARCANTIA (sem worktree): áreas com dono de arquivos, tarefa em .claude/coordenacao/tarefas/<area>.md, quadro, lançar os agentes, pastas de compilação e portas próprias, juntar, definição de pronto e commits por área na main. Use quando o pedido for grande o bastante para vários agentes ("faça tudo isso em paralelo", "lance agentes", "divida o trabalho"), ao escrever ou atualizar o quadro de coordenação, ou ao juntar e commitar o trabalho de agentes.
---

# Agentes em paralelo (para o coordenador)

Regras para todos os agentes: [.claude/coordenacao/README.md](../../coordenacao/README.md). Esta skill é a receita de
quem **coordena** (a sessão principal). O dono quer tudo **na raiz** (`E:\HogwartsLegacy-SDK` ou o clone de quem usa),
na `main`, visível e compartilhado: **nunca** `git worktree`, cópia da pasta ou branch.

## Quando vale a pena

Trabalho que se divide em áreas com **arquivos diferentes** (servidor, painel, mod, desempenho, ferramentas). Se duas
partes precisam editar os mesmos arquivos o tempo todo, é um agente só. Tarefa pequena: faça você mesmo.

## 1. Dividir por área, com dono de arquivos

- Cada área tem **dono exclusivo** de arquivos/pastas (ex.: `crates/arcantia-host/**` é do "editor"). Ninguém edita o que
  é de outro; pede no quadro ("Pedidos entre agentes").
- **Contratos** (tipos do protocolo, formato de arquivo, traits, métodos públicos que várias áreas usam) são seus:
  escreva-os **antes** de lançar os agentes, faça o commit-base e registre no quadro. Depois, só acréscimo.
- **Arquivos compartilhados por natureza** (`world/mod.rs`, `lib.rs`, `net/session.rs`, `runtime/mod.rs`,
  `sync/mod.rs`, `Cargo.toml`, `Cargo.lock`): liste no quadro; mudanças pequenas e localizadas. Método novo em trait
  sempre com implementação padrão.
- Docs têm dono também (`docs/map.md` é de quem faz o mapa). Os outros só fazem link.

## 2. Escrever a tarefa e o quadro

1. `.claude/coordenacao/tarefas/<area>.md`: pedido do dono (com as palavras dele), o que já existe, o que **falta**
   (lista numerada e verificável), arquivos da área e o que **não** pode tocar.
2. `.claude/coordenacao/quadro.md`: linha da área na tabela (dono dos arquivos, pasta de compilação, porta de teste),
   seção "Estado por área" (escrito / falta), contrato e base (commit). Cada agente atualiza **só a própria seção**.

## 3. Lançar os agentes

- Ferramenta `Agent` **sem** `isolation: "worktree"` (o hook `guard` bloqueia). Motivos: o trabalho num worktree fica
  escondido dos outros e do dono, e **subagente em worktree não pode ser retomado depois que o worktree some** (lição
  deste projeto). Na raiz, o resultado fica no disco mesmo se o agente parar no meio.
- Lance os independentes **na mesma mensagem** (rodam em paralelo).
- O prompt é o único contexto do agente. Inclua:
  - "Você trabalha DIRETO NA RAIZ `<caminho>` (main), junto com N outros agentes. Não use worktree. Caminhos absolutos.";
  - "Leia: `CLAUDE.md`, `.claude/coordenacao/README.md`, `quadro.md` (sua área = `<area>`) e
    `.claude/coordenacao/tarefas/<area>.md`", mais as skills da área;
  - pasta de compilação e núcleos: `CARGO_TARGET_DIR=E:/arcantia-targets/ag-<area>` (ou outra pasta **fora** do
    repositório) e `CARGO_BUILD_JOBS=2`; porta de teste própria (ex.: 17950, 17960...) e encerramento só pelo PID;
  - "**Não** faça commit nem push. Nunca `git stash`/`reset --hard`/`checkout --`/`restore`/`clean`/`worktree`.";
  - "`rustfmt --edition 2024 <seus arquivos>`, não `cargo fmt --all`";
  - o que **não** pode editar (arquivos de outras áreas, docs de outros) e o formato do relatório final (arquivos,
    decisões, testes com resultado, o que só se valida no jogo).
- Subagentes recebem o mesmo `session_id` do coordenador; os hooks separam por `agent_id` (lembretes e `check-done`).

## 4. Enquanto rodam

- Não edite arquivos de uma área enquanto o agente dela trabalha. Pedido no quadro → você decide e avisa
  (`SendMessage` para o agente, que continua com o contexto).
- Compilação quebrada **em arquivo de outra área** é normal no meio do trabalho: o agente anota no quadro e tenta de
  novo depois; ninguém "conserta" o arquivo do outro.
- Não "verifique" resultados ainda não entregues nem invente o que um agente fez: espere a notificação.

## 5. Juntar e fechar

1. Leia os relatórios e o quadro. Confira os pontos que o agente marcou como "revisar".
2. Definição de pronto do `CLAUDE.md`, agora no workspace inteiro (você é o único que roda isto):
   `cargo fmt --all`; `cargo clippy -p <crate> --all-targets -- -D warnings` em cada crate alterado (ou
   `cargo ci-check`, mudança ampla); `cargo test -p <crate>` nos alterados e dependentes; `cargo sdk-check` se
   `bindings.toml` mudou; `node .claude/hooks/test-hooks.mjs` se hooks mudaram; docs.
   **Confira o [INSTRUCTIONS.md](../../../INSTRUCTIONS.md):** se alguma área criou um sistema ou mudou o que o dono
   pode customizar (conteúdo, mapa, `server.toml`, painel, API `arcantia.*`, mensagem servidor→cliente), o manual precisa
   ter isso antes do commit (ou vira pendência da área).
3. Commits **por área** na `main` (Conventional Commits em pt-BR: `feat(server): ...`, `feat(host): ...`,
   `chore(ia): ...`), com `git add <arquivos da área>` (nunca `git add -A` com trabalho de outros pela metade), e
   `git push origin main`. Sem branch, PR ou issue.
4. Código que só roda no jogo: "compila, mas não foi validado no jogo" até o teste no jogo real (skill
   `game-testing`), que é do coordenador e só com pedido do dono.
5. Quadro: marque as áreas como concluídas (ou o que ficou) e limpe "Pedidos entre agentes".

## Lições

- Subagente em worktree **não pode ser retomado** depois que o worktree some: tudo na raiz.
- Um índice do git para todos: commit paralelo mistura trabalho pela metade. Só o coordenador faz commit.
- `git stash`/`reset --hard`/`checkout -- <arq>`/`restore`/`clean` apagam trabalho de outros agentes (bloqueados).
- Pastas de compilação separadas evitam a trava do `builds/target/` e recompilações cruzadas; `CARGO_BUILD_JOBS=2` deixa
  a máquina responder com 4–5 agentes.
- Servidores de teste: porta e pasta próprias (`test-server.ps1 -Port <porta>` usa `%TEMP%\arcantia-teste-<porta>`),
  encerrados pelo PID.
- `cargo fmt --all` no meio do trabalho reformata arquivos que outros estão editando: só no fim, pelo coordenador.

## Checklist

- [ ] Contratos escritos, commit-base feito, quadro com áreas, donos, pastas e portas.
- [ ] Uma tarefa por área em `.claude/coordenacao/tarefas/`.
- [ ] Agentes lançados sem worktree, com README + quadro + tarefa no prompt.
- [ ] Definição de pronto rodada pelo coordenador; commits por área; push na `main`.
- [ ] `INSTRUCTIONS.md` cobre o que as áreas acrescentaram ao que o dono pode criar.
- [ ] Quadro atualizado no fim.
