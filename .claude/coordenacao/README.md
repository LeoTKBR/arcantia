# Coordenação de agentes em paralelo

Regras para quando vários agentes de IA trabalham ao mesmo tempo no ARCANTIA. Valem junto com o
[CLAUDE.md](../../CLAUDE.md) da raiz e o [guia para agentes](../../docs/ia.md).

## Onde se trabalha

- **Todos trabalham na raiz do repositório** (`E:\HogwartsLegacy-SDK` ou o clone de quem estiver usando), na
  `main`. **Nunca** em `git worktree`, cópia da pasta ou branch: o dono quer ver e compartilhar tudo no mesmo lugar.
- Skills, hooks, regras e informações de agentes ficam **na raiz**: `.claude/skills/`, `.claude/hooks/`,
  `CLAUDE.md` (raiz e por crate), `docs/ia.md` e esta pasta.

## Como dividir o trabalho

1. O coordenador (a sessão principal) escreve no [quadro](quadro.md) quem é dono de quais arquivos/pastas.
2. Cada agente **só edita os arquivos da sua área**. Precisa mexer em arquivo de outro? Escreva o pedido no quadro
   (seção "Pedidos entre agentes") e siga com outra parte; o dono da área ou o coordenador decide.
3. Arquivos compartilhados por natureza (`runtime/mod.rs`, `world/mod.rs`, `game/mod.rs`, `lib.rs`, `Cargo.toml`)
   recebem **mudanças pequenas e localizadas**. Método novo em trait sempre com implementação padrão.
4. **Contratos** (protocolo, formato do mapa, traits) são do coordenador: só **acréscimo**, e registrado no quadro.

## Compilar e testar sem atrapalhar os outros

- Cada agente usa a **própria pasta de compilação** e poucos núcleos:
  `export CARGO_TARGET_DIR=E:/arcantia-targets/ag-<area>` e `export CARGO_BUILD_JOBS=2`.
- O código é um só: se a compilação quebrar **em arquivo de outra área**, não "conserte" por conta própria. Anote no
  quadro, espere um pouco e tente de novo (o outro agente pode estar no meio de uma edição).
- `cargo fmt` só nos seus arquivos (`rustfmt --edition 2024 <arquivos>`), não `cargo fmt --all` no meio do trabalho
  (reformatar arquivo que outro está editando atrapalha a edição dele). O coordenador roda `cargo fmt --all` no fim.
- Servidores e bots de teste: porta própria por agente (registre no quadro) e encerramento **só pelo PID** criado.

## Git

- **Agentes não fazem commit nem push.** O índice do git é um só; commits paralelos misturariam trabalho pela metade.
  O coordenador revisa, roda a definição de pronto e faz os commits na `main` (por área, Conventional Commits pt-BR).
- Nunca `git stash`, `git checkout -- <arquivo>`, `git reset` ou `git clean`: apagariam o trabalho dos outros.

## Ao terminar

Atualize sua linha no quadro (pronto / falta / validação no jogo) e entregue o relatório final ao coordenador:
arquivos, decisões, testes rodados com resultado e o que só se valida no jogo real.
