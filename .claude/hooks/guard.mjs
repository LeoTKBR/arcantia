#!/usr/bin/env node
// Hook PreToolUse: regras do projeto que não podem depender da memória do agente.
//
// Arquivos (Edit/MultiEdit/Write/NotebookEdit):
//   - migração JÁ versionada em crates/arcantia-server/migrations/*.sql (criar uma nova é livre);
//   - sdk/headers*/**, sdk/dumps/** e crates/arcantia-sdk/src/generated.rs (somente leitura/gerado);
//   - .github/workflows/** (o projeto não usa GitHub Actions).
// Shell (Bash/PowerShell):
//   - matar processo pelo NOME (taskkill /IM, Stop-Process -Name, pkill, killall, Get-Process X | Stop-Process);
//   - gh pr create / gh issue create (trabalho direto na main, sem PR nem issue);
//   - git push forçado ou para branch que não seja main;
//   - criar arquivos em .github/workflows;
//   - o que apaga ou esconde trabalho de OUTROS agentes no diretório compartilhado (todos trabalham na raiz,
//     .claude/coordenacao/README.md): git worktree add, git stash (menos list/show), git checkout de arquivo
//     (`-- <arq>`, `.`) ou -f, git switch -f, git restore no diretório de trabalho, git reset --hard/--merge,
//     git clean (menos -n).
// Agentes: Agent/Task com isolation "worktree" e EnterWorktree (todos trabalham na raiz).
//
// Entrada: JSON do Claude Code no stdin ({ tool_name, tool_input, cwd }).
// Saída: código 2 + motivo no stderr = bloqueado; código 0 = liberado.
// Testes: node .claude/hooks/test-hooks.mjs (casos documentados em .claude/hooks/README.md).

import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { basename, dirname, isAbsolute, resolve } from "node:path";

let input;
try {
  input = JSON.parse(readFileSync(0, "utf8"));
} catch {
  process.exit(0); // entrada inesperada: não interfere
}

const tool = String(input.tool_name ?? "");
const args = input.tool_input ?? {};
const cwd = String(input.cwd || process.env.CLAUDE_PROJECT_DIR || process.cwd());

function block(reason, hint) {
  process.stderr.write(`Bloqueado pela regra do projeto: ${reason}\n${hint}\n`);
  process.exit(2);
}

// ---------------------------------------------------------------------------------------------
// Arquivos
// ---------------------------------------------------------------------------------------------

const norm = (p) => String(p).replace(/\\/g, "/");
const READ_ONLY = [
  [/(^|\/)sdk\/headers[^/]*\//i, "o dump do jogo (sdk/headers*) é somente leitura"],
  [/(^|\/)sdk\/dumps\//i, "os dumps brutos (sdk/dumps) são somente leitura"],
  [
    /(^|\/)crates\/arcantia-sdk\/src\/generated\.rs$/i,
    "generated.rs é gerado: edite sdk/bindings.toml (ou tools/sdk-gen) e rode `cargo sdk-gen`",
  ],
];
const MIGRATION = /(^|\/)crates\/arcantia-server\/migrations\/[^/]+\.sql$/i;
const WORKFLOW = /(^|\/)\.github\/workflows\//i;

function trackedInGit(file) {
  const abs = isAbsolute(file) ? file : resolve(cwd, file);
  if (!existsSync(abs)) return false;
  try {
    execFileSync("git", ["-C", dirname(abs), "ls-files", "--error-unmatch", "--", basename(abs)], {
      stdio: "ignore",
      timeout: 5000,
    });
    return true;
  } catch {
    return false;
  }
}

function checkFile(path) {
  if (typeof path !== "string" || path.length === 0) return;
  const p = norm(path);
  for (const [re, why] of READ_ONLY) {
    if (re.test(p)) block(why, "Veja sdk/CLAUDE.md e a skill sdk-dump.");
  }
  if (WORKFLOW.test(p)) {
    block(
      "o projeto não usa GitHub Actions (decisão do dono)",
      "Valide localmente: cargo fmt/clippy/test dos crates alterados (CLAUDE.md, seção Testes).",
    );
  }
  if (MIGRATION.test(p) && trackedInGit(path)) {
    block(
      `${basename(p)} já está no git: migração aplicada não se edita (o sqlx confere o checksum e o servidor não sobe)`,
      "Crie o próximo número livre em crates/arcantia-server/migrations (veja o README de lá e a skill server-db).",
    );
  }
}

// ---------------------------------------------------------------------------------------------
// Shell
// ---------------------------------------------------------------------------------------------

/**
 * Tira do comando o que é só texto: corpos de heredoc (`<<'EOF' ... EOF`), here-strings do PowerShell
 * (`@' ... '@`) e a mensagem de `git commit -m "..."`/`--message`. Assim uma mensagem de commit ou um
 * script que só CITA `git stash` ou `pkill` não bloqueia.
 */
function stripText(command) {
  return command
    .replace(/<<-?[ \t]*(["']?)(\w+)\1[^\n]*\n[\s\S]*?\n[ \t]*\2[ \t]*(?=\r?\n|$)/g, "")
    .replace(/@(["'])\r?\n[\s\S]*?\r?\n\1@/g, '""')
    .replace(/(\s(?:-m|--message)(?:\s+|=))("(?:[^"\\]|\\.)*"|'[^']*')/g, '$1""');
}

/** Trechos de comando: separa por ; & | quebras de linha, aspas, parênteses e chaves. */
function segments(command) {
  return stripText(command)
    .split(/[;&|\n\r"'`(){}]+/)
    .map((s) =>
      s
        .trim()
        .replace(/^(?:sudo|exec|xargs|start|call|nohup|time|cmd(?:\.exe)?\s+[/-]+c|powershell(?:\.exe)?|pwsh(?:\.exe)?)\s+/i, "")
        .replace(/^(?:-\w+\s+)*/, "")
        .trim(),
    )
    .filter(Boolean);
}

function checkKillByName(command, isPowerShell) {
  const hint =
    "Encerre só pelo PID: `taskkill /PID <pid> /F`, `Stop-Process -Id <pid>` ou " +
    "`python tools/dev-game/hl.py kill <pid>` (PID do jogo: `hl.py pid`).";
  for (const seg of segments(command)) {
    if (/^taskkill(\.exe)?\b/i.test(seg) && /(^|\s)[/-]{1,2}(im|fi)\b/i.test(seg)) {
      block("taskkill por nome/filtro (/IM, /FI) mata processos de outras pessoas e do usuário", hint);
    }
    if (/^(pkill|killall)\b/i.test(seg)) block(`${seg.split(/\s/)[0]} mata processos pelo nome`, hint);
    // `kill` só é o Stop-Process no PowerShell; no bash, `kill -n` é outra coisa (sinal).
    const stopper = isPowerShell ? /^(Stop-Process|spps|kill)\b/i : /^(Stop-Process|spps)\b/i;
    if (stopper.test(seg) && /\s-(N\w*|ProcessN\w*)\b/i.test(seg)) {
      block("Stop-Process -Name mata processos pelo nome", hint);
    }
  }
  const text = stripText(command);
  // wmic: o filtro costuma vir entre aspas, então confere o comando inteiro de cada trecho.
  for (const part of text.split(/[;&|\n\r]+/)) {
    const p = part.trim();
    if (/^wmic(\.exe)?\b/i.test(p) && /\bprocess\b/i.test(p) && /\b(delete|terminate)\b/i.test(p)) {
      block("wmic process ... delete/terminate encerra processos por filtro", hint);
    }
  }
  // Get-Process <nome> | Stop-Process (ou | kill), sem -Id no Get-Process.
  const getter = isPowerShell ? "Get-Process|gps|ps" : "Get-Process|gps";
  const pipe = new RegExp(
    `\\b(?:${getter})\\b([^|;\\n]*)\\|(?:[^|;\\n]*\\|)*\\s*(?:Stop-Process|spps|kill)\\b`,
    "i",
  );
  const m = text.match(pipe);
  if (m && !/\s-Id\b/i.test(m[1])) {
    block("Get-Process <nome> | Stop-Process encerra processos pelo nome", hint);
  }
}

function currentBranch(dir) {
  try {
    return execFileSync("git", ["-C", dir, "symbolic-ref", "--short", "HEAD"], {
      encoding: "utf8",
      stdio: ["ignore", "pipe", "ignore"],
      timeout: 5000,
    }).trim();
  } catch {
    return "";
  }
}

/** `git [-C dir] [-c k=v] [--opções] <sub> <resto...>` → { dir, sub, rest }, ou null se não é git. */
function parseGit(seg) {
  // Redirecionamentos (`> log`, `2>`, `2>/dev/null`; o `&1` de `2>&1` já foi cortado em `segments`) não são
  // argumentos do git: sem isto, `git push origin main 2>&1` lia `2>` como refspec.
  const words = seg
    .replace(/(^|\s)[\d*]?(?:>>?|<)(?:\s*[^\s<>]+)?/g, " ")
    .split(/\s+/)
    .filter(Boolean);
  if (!/^git(\.exe)?$/i.test(words[0] ?? "")) return null;
  let i = 1;
  let dir = cwd;
  // Opções globais antes do subcomando: git -C <dir> -c k=v --no-pager ...
  while (i < words.length && words[i].startsWith("-")) {
    if ((words[i] === "-C" || words[i] === "-c") && i + 1 < words.length) {
      if (words[i] === "-C") dir = isAbsolute(words[i + 1]) ? words[i + 1] : resolve(cwd, words[i + 1]);
      i += 2;
    } else {
      i += 1;
    }
  }
  return { dir, sub: words[i] ?? "", rest: words.slice(i + 1) };
}

const MAIN_REF = /^(?:\+)?(?:[^:]*:)?(?:refs\/heads\/)?main$/;

function checkGitPush({ dir, sub, rest }) {
  if (sub !== "push") return;
  const hint = "Trabalho vai direto na main, sem força: `git push origin main` (CLAUDE.md, seção Git).";
  const positional = [];
  const takesValue = new Set(["-o", "--push-option", "--repo", "--receive-pack", "--exec"]);
  for (let k = 0; k < rest.length; k++) {
    const w = rest[k];
    if (takesValue.has(w)) {
      k += 1; // o valor da opção não é remoto nem refspec
      continue;
    }
    if (/^--(force|force-with-lease|force-if-includes)(=|$)/i.test(w) || /^-[a-z]*f[a-z]*$/i.test(w)) {
      block("git push forçado reescreve o histórico da main", hint);
    }
    if (/^--(mirror|all|delete|prune)$/i.test(w) || /^-d$/i.test(w)) {
      block(`git push ${w} mexe em branches além da main`, hint);
    }
    if (!w.startsWith("-")) positional.push(w);
  }
  const refspecs = positional.slice(1); // o primeiro é o remoto
  for (const ref of refspecs) {
    if (ref.startsWith("+")) block("git push com +refspec é um push forçado", hint);
    if (!MAIN_REF.test(ref)) block(`git push para '${ref}': só a main recebe push`, hint);
  }
  if (refspecs.length === 0) {
    const branch = currentBranch(dir);
    if (branch && branch !== "main") {
      block(`git push sem destino a partir da branch '${branch}' publicaria uma branch que não é a main`, hint);
    }
  }
}

// --- git que apaga ou esconde trabalho de outros agentes -------------------------------------

const SHARED =
  "Vários agentes trabalham ao mesmo tempo no MESMO diretório (a raiz; .claude/coordenacao/README.md), e isto " +
  "apagaria ou esconderia o trabalho deles, que ainda não tem commit.";
const UNDO_HINT =
  "Para desfazer só a SUA mudança, edite o arquivo de volta (Edit/Write); para ver o que mudou, " +
  "`git diff -- <arquivo>`; para guardar uma versão, copie o arquivo para o scratchpad. Precisa mesmo descartar " +
  'algo? Peça ao coordenador ou ao dono (seção "Pedidos entre agentes" do quadro).';

/** Alguma opção curta (inclusive combinada: `-fd`, `-SW`) com a letra, ou longa com o nome? */
function hasFlag(rest, short, longs) {
  return rest.some(
    (w) =>
      (short !== null && /^-[a-zA-Z]+$/.test(w) && w.slice(1).includes(short)) ||
      longs.includes(w.split("=")[0]),
  );
}

function checkGitDestructive({ dir, sub, rest }) {
  const end = rest.indexOf("--");
  const opts = end === -1 ? rest : rest.slice(0, end);
  const positional = opts.filter((w) => !w.startsWith("-"));
  switch (sub) {
    case "worktree":
      if (positional[0] === "add") {
        block(
          "`git worktree add`: todos os agentes trabalham na raiz, nunca em worktree (pedido do dono). O worktree " +
            "esconde o trabalho dos outros e, quando some, leva junto o que não teve commit",
          "Trabalhe direto na raiz, na main, com pasta de compilação própria (CARGO_TARGET_DIR=E:/arcantia-targets/ag-<area> " +
            "e CARGO_BUILD_JOBS=2). Veja .claude/coordenacao/README.md e a skill parallel-agents.",
        );
      }
      break;
    case "stash": {
      const action = positional[0] ?? "push";
      if (!["list", "show"].includes(action)) {
        block(
          `\`git stash${positional[0] ? ` ${action}` : ""}\` tira do diretório (ou devolve por cima) as mudanças de ` +
            `TODOS os agentes. ${SHARED}`,
          `${UNDO_HINT} (\`git stash list\` e \`git stash show\` são liberados.)`,
        );
      }
      break;
    }
    case "checkout": {
      const isPath = (w) =>
        w === "." || w === "*" || w.startsWith("./") || w.startsWith(":/") ||
        existsSync(isAbsolute(w) ? w : resolve(dir, w));
      if (end !== -1 || positional.some(isPath)) {
        block(`\`git checkout\` de arquivo descarta as mudanças dele no diretório. ${SHARED}`, UNDO_HINT);
      }
      if (hasFlag(opts, "f", ["--force", "--discard-changes", "--ours", "--theirs"])) {
        block(`\`git checkout -f\` descarta mudanças locais. ${SHARED}`, UNDO_HINT);
      }
      break;
    }
    case "switch":
      if (hasFlag(opts, "f", ["--force", "--discard-changes"])) {
        block(`\`git switch --discard-changes\` descarta mudanças locais. ${SHARED}`, UNDO_HINT);
      }
      break;
    case "restore": {
      const staged = hasFlag(opts, "S", ["--staged"]);
      const worktree = hasFlag(opts, "W", ["--worktree"]);
      if (!staged || worktree) {
        block(
          `\`git restore\` no diretório de trabalho descarta mudanças. ${SHARED}`,
          `${UNDO_HINT} (\`git restore --staged <arquivo>\`, que só mexe no índice, é liberado.)`,
        );
      }
      break;
    }
    case "reset": {
      const mode = opts.find((w) => w === "--hard" || w === "--merge");
      if (mode) block(`\`git reset ${mode}\` descarta mudanças do diretório. ${SHARED}`, UNDO_HINT);
      break;
    }
    case "clean":
      if (!hasFlag(opts, "n", ["--dry-run"])) {
        block(
          "`git clean` apaga arquivos sem commit, inclusive os que outros agentes acabaram de criar. " + SHARED,
          "Para ver o que seria apagado: `git clean -n`. Apague só os SEUS arquivos, um por um.",
        );
      }
      break;
    default:
      break;
  }
}

function checkShell(command, isPowerShell) {
  checkKillByName(command, isPowerShell);
  for (const seg of segments(command)) {
    if (/^gh(\.exe)?\s+(pr\s+create|issue\s+create)\b/i.test(seg)) {
      block(
        `\`${seg.split(/\s+/).slice(0, 3).join(" ")}\`: o projeto não usa pull requests nem issues`,
        "Commit direto na main (CLAUDE.md, seção Git).",
      );
    }
    const git = parseGit(seg);
    if (git) {
      checkGitPush(git);
      checkGitDestructive(git);
    }
  }
  // Criar/copiar/gravar em .github/workflows (ler e apagar continuam livres).
  const text = stripText(command);
  const wf = String.raw`\.github[\\/]+workflows`;
  const writesWorkflow =
    new RegExp(String.raw`(^|[\s;&|(])(mkdir|md|touch|cp|mv|install|tee|ln|New-Item|ni|Copy-Item|cpi|copy|Move-Item|mi|move|Set-Content|sc|Add-Content|ac|Out-File)\b[^;&|\n]*${wf}`, "i").test(text) ||
    new RegExp(String.raw`>>?\s*["']?[^\s"';&|]*${wf}`, "i").test(text);
  if (writesWorkflow) {
    block(
      "o projeto não usa GitHub Actions (decisão do dono)",
      "Valide localmente: cargo fmt/clippy/test dos crates alterados (CLAUDE.md, seção Testes).",
    );
  }
}

// ---------------------------------------------------------------------------------------------
// Agentes
// ---------------------------------------------------------------------------------------------

const ROOT_HINT =
  "Lance o agente sem `isolation`, trabalhando na raiz, com o prompt apontando para .claude/coordenacao/README.md, " +
  "o quadro e a tarefa em .claude/coordenacao/tarefas/<area>.md (skill parallel-agents).";

switch (tool) {
  case "Edit":
  case "MultiEdit":
  case "Write":
  case "NotebookEdit":
    checkFile(args.file_path ?? args.notebook_path);
    break;
  case "Bash":
    checkShell(String(args.command ?? ""), false);
    break;
  case "PowerShell":
    checkShell(String(args.command ?? ""), true);
    break;
  case "Agent":
  case "Task":
    if (String(args.isolation ?? "") === "worktree") {
      block(
        'agente com `isolation: "worktree"`: todos os agentes trabalham na raiz (pedido do dono). O trabalho dele ' +
          "ficaria escondido dos outros, e subagente em worktree não pode ser retomado depois que o worktree some",
        ROOT_HINT,
      );
    }
    break;
  case "EnterWorktree":
    block("EnterWorktree: todos trabalham na raiz do repositório, nunca em worktree (pedido do dono)", ROOT_HINT);
    break;
  default:
    break;
}
process.exit(0);
