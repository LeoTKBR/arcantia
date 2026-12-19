# Tarefa: estrutura-ia (skills, hooks, regras e ferramentas para agentes)

Pedido do dono: toda a estrutura do projeto em skills, regras e hooks, e tudo que ajude a IA a mexer no cliente e a
criar sistemas no servidor que influenciam e modificam o cliente; **tudo na raiz**, bem estruturado, com os agentes
trabalhando na raiz e compartilhando dados, informações e estruturas.

## Já feito (no diretório de trabalho)

11 skills em `.claude/skills/`, hooks `guard.mjs`/`remind.mjs`/`check-done.mjs` + `test-hooks.mjs` (83 casos) e
`README.md`, `CLAUDE.md` por crate (server, host, protocol, sdk; mod revisado), `docs/ia.md`, `tools/dev-game/`.

## Falta

1. Coordenação na estrutura: seção "Agentes em paralelo" no `CLAUDE.md` da raiz e em `docs/ia.md` apontando para
   `.claude/coordenacao/` (trabalhar na raiz, nunca worktree, agentes sem commit, quadro, tarefas em
   `.claude/coordenacao/tarefas/`, pasta de compilação própria); skill `parallel-agents` para o coordenador (dividir,
   escrever a tarefa em `tarefas/`, lançar agentes **sem** `isolation: worktree`, quadro, juntar, definição de pronto,
   commits por área).
2. Hooks: nada pode bloquear trabalho normal na raiz; `guard` bloqueia `git worktree add`, `git stash`,
   `git checkout -- <arq>`, `git restore`, `git reset --hard` e `git clean` (apagam trabalho de outros agentes);
   o `Stop`/`check-done` não pode travar subagentes a cada parada (lembrar sem bloquear, ou só no coordenador);
   testes atualizados em `test-hooks.mjs` e no README dos hooks.
3. Limpar o estado dos testes dos hooks (`%TEMP%\claude-arcantia-hooks\`, `demo1.json`) e fazer o teste limpar o que cria.
4. Testar `tools/dev-game/test-server.ps1 start/stop` com servidor real na porta 17980 (encerrar só pelo PID).
5. Conferir que `build.bat`/`build.sh` preservam `mapa\` (área do servidor-mapa: só conferir e anotar no quadro).
