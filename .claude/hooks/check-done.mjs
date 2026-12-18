#!/usr/bin/env node
// Hook Stop: antes de a sessão encerrar a vez, confere a formatação dos arquivos .rs que ESTA sessão
// editou (anotados pelo remind.mjs no PostToolUse). Se algum estiver sem rustfmt, devolve a vez uma
// única vez com a definição de pronto do CLAUDE.md.
//
// Trabalho em paralelo na raiz (.claude/coordenacao/README.md): vários agentes editam o mesmo
// diretório, e o arquivo pela metade de um não pode travar o outro. Por isso:
//   - só os .rs editados por esta sessão (e não por subagentes dela: cada um tem a sua lista) contam;
//     o `git status` não é usado;
//   - arquivo que o rustfmt não consegue ler (erro de sintaxe, edição em andamento) não bloqueia;
//   - sem sessão, sem estado, sem rustfmt ou se demorar: libera;
//   - com `stop_hook_active` (já devolvido uma vez nesta parada): sempre libera, nunca prende em laço.
// Subagentes disparam SubagentStop, que não está registrado: este hook não os afeta.
//
// Entrada: JSON do Claude Code no stdin ({ session_id, agent_id?, cwd, stop_hook_active }).
// Saída: código 2 + stderr = o agente continua e vê a mensagem; código 0 = pode parar.
// Testes: node .claude/hooks/test-hooks.mjs

import { spawnSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { isAbsolute, resolve } from "node:path";
import { agentKey, loadState } from "./state.mjs";

let input;
try {
  input = JSON.parse(readFileSync(0, "utf8"));
} catch {
  process.exit(0);
}
if (input.stop_hook_active || !input.session_id) process.exit(0);

const cwd = String(input.cwd || process.env.CLAUDE_PROJECT_DIR || process.cwd());
const norm = (p) => String(p).replace(/\\/g, "/").replace(/^\/\/\?\//, "");
const edited = loadState(input.session_id).rs[agentKey(input)];
if (!Array.isArray(edited)) process.exit(0);

const files = edited
  .map((p) => (isAbsolute(p) ? p : resolve(cwd, p)))
  .filter((p) => p.endsWith(".rs") && !/(^|[\\/])sdk[\\/]/.test(p) && existsSync(p));
if (files.length === 0) process.exit(0);

const result = spawnSync("rustfmt", ["--check", "--edition", "2024", ...files], {
  cwd,
  encoding: "utf8",
  timeout: 50000,
  maxBuffer: 16 * 1024 * 1024,
});
if (result.error || result.status === null || result.status === 0) process.exit(0);

// Só "Diff in <arquivo>" conta. Erro de sintaxe (arquivo no meio de uma edição) não bloqueia.
const unformatted = new Set();
for (const m of String(result.stdout).matchAll(/^Diff in (.+?)(?: at line \d+)?:\s*$/gm)) {
  unformatted.add(norm(m[1]));
}
if (unformatted.size === 0) process.exit(0);

const list = [...unformatted];
const shown = list.slice(0, 10).join(", ") + (list.length > 10 ? "..." : "");
process.stderr.write(
  `Arquivos .rs que você editou estão sem rustfmt: ${shown}\n` +
    `Formate só os seus: rustfmt --edition 2024 ${list.slice(0, 10).join(" ")}\n` +
    "(Em trabalho paralelo não rode `cargo fmt --all`: ele reformata arquivos que outros agentes estão editando; " +
    "o coordenador roda no fim.)\n" +
    "Definição de pronto (CLAUDE.md): 1) fmt; 2) cargo clippy -p <crate> --all-targets -- -D warnings nos crates " +
    "alterados; 3) cargo test -p <crate> dos alterados e dependentes; 4) sdk-gen se mexeu em bindings.toml; " +
    '5) regras de protocolo; 6) docs; 7) código do jogo: "compila, mas não foi validado no jogo".\n',
);
process.exit(2);
