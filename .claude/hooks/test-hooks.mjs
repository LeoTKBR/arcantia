#!/usr/bin/env node
// Testes dos hooks do projeto: cada caso manda um JSON no stdin do hook e confere o código de saída
// (0 = liberado, 2 = bloqueado) e, quando importa, a saída. Não lê nenhum segredo: os casos do
// protect-env só citam caminhos.
//
// Tudo o que o teste cria (repositórios git de teste e o estado dos hooks, via ARCANTIA_HOOKS_STATE_DIR) fica
// numa pasta temporária própria, apagada no fim, mesmo se um caso falhar. Nada vai para
// %TEMP%\claude-arcantia-hooks (o estado das sessões de verdade).
//
// Uso: node .claude/hooks/test-hooks.mjs        (sai com 1 se algum caso falhar)

import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const repo = resolve(here, "..", "..");
const hook = (name) => join(here, name);

const tmp = mkdtempSync(join(tmpdir(), "arcantia-hook-test-"));
const env = { ...process.env, ARCANTIA_HOOKS_STATE_DIR: join(tmp, "estado") };

function run(name, payload) {
  const r = spawnSync(process.execPath, [hook(name)], {
    input: JSON.stringify(payload),
    encoding: "utf8",
    timeout: 60000,
    env,
  });
  return { code: r.status, out: r.stdout ?? "", err: r.stderr ?? "" };
}

const bash = (command, cwd = repo) => ({ tool_name: "Bash", tool_input: { command }, cwd });
const ps = (command, cwd = repo) => ({ tool_name: "PowerShell", tool_input: { command }, cwd });
const edit = (file_path) => ({ tool_name: "Edit", tool_input: { file_path }, cwd: repo });
const write = (file_path) => ({ tool_name: "Write", tool_input: { file_path }, cwd: repo });

let failed = 0;
let total = 0;
try {
  // Repositórios temporários: um na main e um noutra branch (git push sem destino) e um para o Stop.
  const git = (cwd, ...args) => execFileSync("git", ["-C", cwd, ...args], { stdio: "ignore" });
  const onMain = join(tmp, "na-main");
  const onOther = join(tmp, "noutra");
  for (const [dir, branch] of [[onMain, "main"], [onOther, "outra"]]) {
    execFileSync("git", ["init", "-q", "-b", branch, dir], { stdio: "ignore" });
  }
  const stopRepo = join(tmp, "stop");
  execFileSync("git", ["init", "-q", "-b", "main", stopRepo], { stdio: "ignore" });
  writeFileSync(join(stopRepo, "rustfmt.toml"), 'edition = "2024"\n');
  writeFileSync(join(stopRepo, "README.md"), "x\n");
  git(stopRepo, "add", ".");
  git(stopRepo, "-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "x");

  const migration = join(repo, "crates", "arcantia-server", "migrations", "0001_contas.sql");
  const session = `teste-${process.pid}-${Date.now()}`;

  // Stop: cada "sessão" é um agente; os arquivos ficam no repositório de teste.
  const libRs = join(stopRepo, "lib.rs");
  const otherRs = join(stopRepo, "outro.rs");
  const brokenRs = join(stopRepo, "quebrado.rs");
  const ugly = "fn  main( ){let x=1;}\n";
  const pretty = "fn main() {\n    let _x = 1;\n}\n";
  const put = (file, text) => () => writeFileSync(file, text);
  const stop = (session_id, extra = {}) => ({
    hook_event_name: "Stop",
    session_id,
    cwd: stopRepo,
    stop_hook_active: false,
    ...extra,
  });
  const edited = (session_id, file_path, extra = {}) => ({
    tool_name: "Write",
    tool_input: { file_path },
    cwd: stopRepo,
    session_id,
    ...extra,
  });
  const sA = `${session}-A`; // editou lib.rs
  const sB = `${session}-B`; // outro agente: não editou nada
  const sC = `${session}-C`; // só um subagente dele editou outro.rs
  const sD = `${session}-D`; // arquivo no meio de uma edição (não compila)

  // [hook, título, entrada, código esperado, texto esperado ("" = stdout vazio), preparação]
  const cases = [
    // ---------------- guard.mjs: arquivos ----------------
    ["guard", "Edit em migração já versionada", edit(migration), 2],
    ["guard", "Write de migração nova", write(join(repo, "crates/arcantia-server/migrations/0999_nova.sql")), 0],
    ["guard", "Edit no README das migrações", edit(join(repo, "crates/arcantia-server/migrations/README.md")), 0],
    ["guard", "Edit em sdk/headers-1613387", edit("sdk/headers-1613387/Engine_classes.h"), 2],
    ["guard", "Write em sdk/headers (antigo)", write("E:\\x\\sdk\\headers\\Phoenix_classes.h"), 2],
    ["guard", "Write em sdk/dumps", write("sdk/dumps/ObjectsDump_00.txt"), 2],
    ["guard", "Edit em generated.rs", edit("crates/arcantia-sdk/src/generated.rs"), 2],
    ["guard", "Edit em bindings.toml", edit("sdk/bindings.toml"), 0],
    ["guard", "Edit em crates/arcantia-sdk/src/ue.rs", edit("crates/arcantia-sdk/src/ue.rs"), 0],
    ["guard", "Edit em tools/sdk-gen", edit("tools/sdk-gen/src/main.rs"), 0],
    ["guard", "Write de workflow", write(".github/workflows/ci.yml"), 2],
    ["guard", "Edit no quadro de coordenação", edit(join(repo, ".claude/coordenacao/quadro.md")), 0],
    // ---------------- guard.mjs: processos ----------------
    ["guard", "taskkill /IM", bash("taskkill /IM HogwartsLegacy.exe /F"), 2],
    ["guard", "taskkill -im (minúsculo)", bash("taskkill -im arcantia-server.exe -f"), 2],
    ["guard", "cmd //c taskkill //IM (Git Bash)", bash("cmd //c taskkill //IM arcantia-launcher.exe //F"), 2],
    ["guard", "taskkill /FI", bash('taskkill /FI "IMAGENAME eq arcantia*"'), 2],
    ["guard", "taskkill /PID", bash("taskkill /PID 1234 /F"), 0],
    ["guard", "taskkill //PID (Git Bash)", bash("taskkill //PID 1234 //F"), 0],
    ["guard", "Stop-Process -Name", ps("Stop-Process -Name HogwartsLegacy -Force"), 2],
    ["guard", "Stop-Process -ProcessName", ps("Stop-Process -ProcessName arcantia-server"), 2],
    ["guard", "kill -Name (PowerShell)", ps("kill -Name arcantia-bot"), 2],
    ["guard", "Stop-Process -Id", ps("Stop-Process -Id 1234 -Force -Confirm:$false"), 0],
    ["guard", "Get-Process X | Stop-Process", ps("Get-Process arcantia-server | Stop-Process -Force"), 2],
    ["guard", "gps -Name X | kill", ps("gps -Name arcantia* | kill"), 2],
    ["guard", "Get-Process | Where-Object | Stop-Process", ps("Get-Process | Where-Object { $_.Name -like 'arcantia*' } | Stop-Process"), 2],
    ["guard", "Get-Process -Id N | Stop-Process", ps("Get-Process -Id 1234 | Stop-Process"), 0],
    ["guard", "Get-Process (só listar)", ps("Get-Process | Sort-Object CPU | Select-Object -First 5"), 0],
    ["guard", "powershell -Command Stop-Process -Name", bash('powershell -NoProfile -Command "Stop-Process -Name arcantia-server"'), 2],
    ["guard", "pkill", bash("pkill -f arcantia-server"), 2],
    ["guard", "killall", bash("killall arcantia-server"), 2],
    ["guard", "kill PID (bash)", bash("kill 1234"), 0],
    ["guard", "kill -n SINAL PID (bash)", bash("kill -n 9 1234"), 0],
    ["guard", "wmic process delete", bash("wmic process where name='x.exe' delete"), 2],
    // ---------------- guard.mjs: git/gh ----------------
    ["guard", "gh pr create", bash("gh pr create --title x --body y"), 2],
    ["guard", "gh issue create", bash("gh issue create --title x"), 2],
    ["guard", "gh pr list", bash("gh pr list"), 0],
    ["guard", "git push origin main", bash("git push origin main"), 0],
    ["guard", "git push -u origin main", bash("git push -u origin main"), 0],
    ["guard", "git push origin HEAD:main", bash("git push origin HEAD:main"), 0],
    ["guard", "git -C dir push origin main", bash("git -C E:/HogwartsLegacy-SDK push origin main"), 0],
    ["guard", "git push -o opção origin main", bash("git push -o ci.skip origin main"), 0],
    ["guard", "git push --force", bash("git push --force origin main"), 2],
    ["guard", "git push -f", bash("git push -f origin main"), 2],
    ["guard", "git push --force-with-lease", bash("git push --force-with-lease origin main"), 2],
    ["guard", "git push origin +main", bash("git push origin +main"), 2],
    ["guard", "git push para outra branch", bash("git push origin minha-branch"), 2],
    ["guard", "git push origin HEAD:outra", bash("git push origin HEAD:outra"), 2],
    ["guard", "git push --delete", bash("git push origin --delete velha"), 2],
    ["guard", "git push sem destino estando na main", bash("git push", onMain), 0],
    ["guard", "git push sem destino noutra branch", bash("git push", onOther), 2],
    ["guard", "cd && git push origin main", bash("cd /e/HogwartsLegacy-SDK && git push origin main"), 0],
    ["guard", "git push origin main 2>&1 | tail", bash("git push origin main 2>&1 | tail -3"), 0],
    ["guard", "git push origin main > log", bash("git push origin main > push.log 2>/dev/null"), 0],
    ["guard", "git push para outra branch com 2>&1", bash("git push origin outra 2>&1"), 2],
    ["guard", "git status", bash("git status --short"), 0],
    ["guard", "git commit com texto que cita push --force", bash('git commit -m "docs: nunca use git push --force"'), 0],
    ["guard", "commit por heredoc citando pkill/taskkill", bash("git commit -F - <<'EOF'\nchore: hooks\n\n- bloqueia pkill e taskkill /IM\nEOF"), 0],
    ["guard", "git log/diff", bash("git log --oneline -5 && git diff --stat"), 0],
    ["guard", "hl.py kill <pid>", bash("python tools/dev-game/hl.py kill 1234"), 0],
    ["guard", "test-server.ps1 stop", ps("powershell -NoProfile -File tools/dev-game/test-server.ps1 stop"), 0],
    ["guard", "build da DLL de dev", bash("cargo build --release -p arcantia-mod --features arcantia-mod/dev-console"), 0],
    ["guard", "cargo", bash("cargo clippy -p arcantia-server --all-targets -- -D warnings"), 0],
    ["guard", "cargo test com filtro", bash("cargo test -p arcantia-protocol codec"), 0],
    ["guard", "cargo com pasta de compilação própria", bash("CARGO_TARGET_DIR=E:/arcantia-targets/ag-tools CARGO_BUILD_JOBS=2 cargo build -p arcantia-server"), 0],
    // ---------------- guard.mjs: trabalho de outros agentes na raiz ----------------
    ["guard", "git worktree add", bash("git worktree add ../arcantia-outra"), 2, "worktree"],
    ["guard", "git -C dir worktree add", bash("git -C E:/HogwartsLegacy-SDK worktree add -b x ../y"), 2],
    ["guard", "git worktree list", bash("git worktree list"), 0],
    ["guard", "git worktree prune", bash("git worktree prune"), 0],
    ["guard", "git stash", bash("git stash"), 2, "TODOS"],
    ["guard", "git stash push -m", bash('git stash push -m "wip"'), 2],
    ["guard", "git stash -u", bash("git stash -u"), 2],
    ["guard", "git stash pop", bash("git stash pop"), 2],
    ["guard", "git stash apply", bash("git stash apply stash@{0}"), 2],
    ["guard", "git stash drop", bash("git stash drop"), 2],
    ["guard", "git stash clear", bash("git stash clear"), 2],
    ["guard", "git stash (PowerShell, no meio)", ps("cargo build; git stash; cargo test"), 2],
    ["guard", "git stash list", bash("git stash list"), 0],
    ["guard", "git stash show", bash("git stash show -p"), 0],
    ["guard", "git checkout -- arquivo", bash("git checkout -- crates/arcantia-server/src/lib.rs"), 2, "Edit/Write"],
    ["guard", "git checkout HEAD -- arquivo", bash("git checkout HEAD -- CLAUDE.md"), 2],
    ["guard", "git checkout .", bash("git checkout ."), 2],
    ["guard", "git checkout arquivo (sem --)", bash("git checkout crates/arcantia-server/src/lib.rs"), 2],
    ["guard", "git checkout -f", bash("git checkout -f main"), 2],
    ["guard", "git checkout main", bash("git checkout main"), 0],
    ["guard", "git switch --discard-changes", bash("git switch --discard-changes main"), 2],
    ["guard", "git switch main", bash("git switch main"), 0],
    ["guard", "git restore arquivo", bash("git restore crates/arcantia-server/src/lib.rs"), 2, "--staged"],
    ["guard", "git restore .", ps("git restore ."), 2],
    ["guard", "git restore --staged --worktree", bash("git restore --staged --worktree CLAUDE.md"), 2],
    ["guard", "git restore -SW", bash("git restore -SW CLAUDE.md"), 2],
    ["guard", "git restore --staged (só o índice)", bash("git restore --staged CLAUDE.md"), 0],
    ["guard", "git restore -S (só o índice)", bash("git restore -S CLAUDE.md"), 0],
    ["guard", "git reset --hard", bash("git reset --hard"), 2],
    ["guard", "cd && git reset --hard HEAD~1", bash("cd /e/HogwartsLegacy-SDK && git reset --hard HEAD~1"), 2],
    ["guard", "git reset --merge", bash("git reset --merge"), 2],
    ["guard", "git reset (índice)", bash("git reset HEAD CLAUDE.md"), 0],
    ["guard", "git reset --soft", bash("git reset --soft HEAD~1"), 0],
    ["guard", "git clean -fd", bash("git clean -fd"), 2, "git clean -n"],
    ["guard", "git clean -xdf", ps("git clean -xdf"), 2],
    ["guard", "bash -c \"git clean -f\"", bash('bash -c "git clean -f"'), 2],
    ["guard", "git clean -n", bash("git clean -n"), 0],
    ["guard", "git clean --dry-run -d", bash("git clean --dry-run -d"), 0],
    ["guard", "git diff -- arquivo", bash("git diff -- crates/arcantia-server/src/lib.rs"), 0],
    ["guard", "git log -- arquivo", bash("git log --oneline -- CLAUDE.md"), 0],
    ["guard", "git add -- arquivo", bash("git add -- CLAUDE.md"), 0],
    ["guard", "git show HEAD:arquivo", bash("git show HEAD:CLAUDE.md"), 0],
    ["guard", "commit -m citando git stash", bash('git commit -m "git stash e git reset --hard apagam trabalho"'), 0],
    ["guard", "commit por heredoc citando git clean/reset", bash("git commit -F - <<'EOF'\nchore(ia): guarda da raiz\n\ngit clean -fd e git reset --hard ficam bloqueados\ngit stash também\nEOF"), 0],
    ["guard", "commit por $(cat <<EOF) citando git restore", bash("git commit -m \"$(cat <<'EOF'\nfix: x\n\ngit restore . apagaria tudo\nEOF\n)\""), 0],
    ["guard", "commit por here-string (PowerShell) citando git stash", ps("git commit -m @'\nchore: x\n\ngit stash pop e git checkout -- a.rs\n'@"), 0],
    // ---------------- guard.mjs: agentes ----------------
    ["guard", "Agent com isolation worktree", { tool_name: "Agent", tool_input: { prompt: "x", isolation: "worktree" }, cwd: repo }, 2, "raiz"],
    ["guard", "Task com isolation worktree", { tool_name: "Task", tool_input: { prompt: "x", isolation: "worktree" }, cwd: repo }, 2],
    ["guard", "Agent na raiz (sem isolation)", { tool_name: "Agent", tool_input: { prompt: "x", subagent_type: "general-purpose" }, cwd: repo }, 0],
    ["guard", "EnterWorktree", { tool_name: "EnterWorktree", tool_input: {}, cwd: repo }, 2],
    // ---------------- guard.mjs: workflows pelo shell ----------------
    ["guard", "mkdir .github/workflows", bash("mkdir -p .github/workflows"), 2],
    ["guard", "redirecionar para workflow", bash("echo x > .github/workflows/ci.yml"), 2],
    ["guard", "New-Item em workflows", ps("New-Item -ItemType File .github\\workflows\\ci.yml"), 2],
    ["guard", "listar workflows", bash("ls .github/workflows"), 0],
    ["guard", "git rm de workflow", bash("git rm .github/workflows/ci.yml"), 0],
    // ---------------- remind.mjs ----------------
    ["remind", "messages.rs (1ª vez)", { ...edit("crates/arcantia-protocol/src/messages.rs"), session_id: session }, 0, "PROTOCOL_VERSION"],
    ["remind", "messages.rs (2ª vez, mesma sessão)", { ...edit("crates/arcantia-protocol/src/messages.rs"), session_id: session }, 0, ""],
    ["remind", "world_map.rs (mesma regra, já lembrada)", { ...edit("crates/arcantia-protocol/src/world_map.rs"), session_id: session }, 0, ""],
    ["remind", "world_map.rs (outra sessão)", { ...edit("crates/arcantia-protocol/src/world_map.rs"), session_id: `${session}b` }, 0, "variante nova"],
    ["remind", "bindings.toml", { ...edit("sdk/bindings.toml"), session_id: session }, 0, "cargo sdk-gen"],
    ["remind", "ue/hooks.rs", { ...edit("crates/arcantia-mod/src/ue/hooks.rs"), session_id: session }, 0, "SAFETY"],
    ["remind", "ue_bridge/map.rs (outra sessão)", { ...edit("E:\\r\\crates\\arcantia-mod\\src\\game\\ue_bridge\\map.rs"), session_id: `${session}c` }, 0, "game thread"],
    ["remind", "server.example.toml", { ...edit("config/server.example.toml"), session_id: session }, 0, "settings.rs"],
    ["remind", "api.js", { ...edit("crates/arcantia-server/src/mods/js/api.js"), session_id: session }, 0, "ModAction"],
    ["remind", "migração nova", { ...write("crates/arcantia-server/migrations/0014_mapa.sql"), session_id: session }, 0, "MemoryDb"],
    ["remind", "arquivo comum", { ...edit("crates/arcantia-server/src/world/chat.rs"), session_id: session }, 0, ""],
    ["remind", "mesma sessão, subagente 1 (vê o seu lembrete)", { ...edit("crates/arcantia-protocol/src/messages.rs"), session_id: session, agent_id: "ag-1" }, 0, "PROTOCOL_VERSION"],
    ["remind", "mesma sessão, subagente 1 de novo", { ...edit("crates/arcantia-protocol/src/messages.rs"), session_id: session, agent_id: "ag-1" }, 0, ""],
    ["remind", "mesma sessão, subagente 2 (vê o seu lembrete)", { ...edit("crates/arcantia-protocol/src/messages.rs"), session_id: session, agent_id: "ag-2" }, 0, "PROTOCOL_VERSION"],
    // INSTRUCTIONS.md: soma-se à mensagem dos outros lembretes, uma vez por agente.
    ["remind", "INSTRUCTIONS: messages.rs (sessão nova)", { ...edit("crates/arcantia-protocol/src/messages.rs"), session_id: `${session}i1` }, 0, "INSTRUCTIONS.md"],
    ["remind", "INSTRUCTIONS: api.js junto com o lembrete da API", { ...edit("crates/arcantia-server/src/mods/js/api.js"), session_id: `${session}i2` }, 0, "INSTRUCTIONS.md"],
    ["remind", "INSTRUCTIONS: api.js mantém o lembrete da API", { ...edit("crates/arcantia-server/src/mods/js/api.js"), session_id: `${session}i3` }, 0, "ModAction"],
    ["remind", "INSTRUCTIONS: config/content (1ª vez)", { ...write("config/content/criaturas/lobos.toml"), session_id: `${session}i4` }, 0, "INSTRUCTIONS.md"],
    ["remind", "INSTRUCTIONS: config/content (2ª vez, mesma sessão)", { ...edit("config/content/itens/exemplos.toml"), session_id: `${session}i4` }, 0, ""],
    ["remind", "INSTRUCTIONS: content/validate.rs (caminho Windows)", { ...edit("E:\\r\\crates\\arcantia-server\\src\\content\\validate.rs"), session_id: `${session}i5` }, 0, "INSTRUCTIONS.md"],
    ["remind", "INSTRUCTIONS: map/model.rs", { ...edit("crates/arcantia-server/src/map/model.rs"), session_id: `${session}i6` }, 0, "INSTRUCTIONS.md"],
    ["remind", "INSTRUCTIONS: subagente vê o seu", { ...edit("crates/arcantia-server/src/map/model.rs"), session_id: `${session}i6`, agent_id: "ag-i" }, 0, "INSTRUCTIONS.md"],
    ["remind", "INSTRUCTIONS: map/mod.rs não lembra", { ...edit("crates/arcantia-server/src/map/mod.rs"), session_id: `${session}i7` }, 0, ""],
    ["remind", "INSTRUCTIONS: world/map não lembra", { ...edit("crates/arcantia-server/src/world/map/doors.rs"), session_id: `${session}i7` }, 0, ""],
    ["remind", "INSTRUCTIONS: config/mapa não lembra", { ...edit("config/mapa/exemplo.toml"), session_id: `${session}i7` }, 0, ""],
    // ---------------- check-done.mjs (Stop): só os .rs que a própria sessão editou ----------------
    ["check-done", "sessão sem nada editado", stop(sB), 0],
    ["check-done", "sem session_id", { hook_event_name: "Stop", cwd: stopRepo, stop_hook_active: false }, 0],
    ["remind", "A edita lib.rs (anotado)", edited(sA, libRs), 0, "", put(libRs, ugly)],
    ["check-done", "A: lib.rs dela sem rustfmt", stop(sA), 2, "rustfmt --edition 2024"],
    ["check-done", "A: já devolvido uma vez (stop_hook_active)", stop(sA, { stop_hook_active: true }), 0],
    ["check-done", "B: lib.rs de outro agente pela metade não trava B", stop(sB), 0],
    ["remind", "subagente de C edita outro.rs", edited(sC, otherRs, { agent_id: "sub-1" }), 0, "", put(otherRs, ugly)],
    ["check-done", "C: arquivo do subagente não trava a sessão principal", stop(sC), 0],
    ["remind", "D edita quebrado.rs (no meio da edição)", edited(sD, brokenRs), 0, "", put(brokenRs, "fn main( {\n")],
    ["check-done", "D: erro de sintaxe não bloqueia", stop(sD), 0],
    ["check-done", "A: lib.rs formatado", stop(sA), 0, undefined, put(libRs, pretty)],
    // ---------------- protect-env.mjs (continua funcionando) ----------------
    ["protect-env", "Read em keys/pixellab.env", { tool_name: "Read", tool_input: { file_path: "keys/pixellab.env" } }, 2],
    ["protect-env", "cat .env", bash("cat .env"), 2],
    ["protect-env", "Read de código", { tool_name: "Read", tool_input: { file_path: "crates/arcantia-server/src/lib.rs" } }, 0],
    ["protect-env", "cargo build", bash("cargo build -p arcantia-server"), 0],
  ];

  total = cases.length;
  for (const [hookName, title, payload, expected, expectOut, setup] of cases) {
    if (setup) setup();
    const r = run(`${hookName}.mjs`, payload);
    let ok = r.code === expected;
    if (ok && expectOut !== undefined) {
      const text = r.out + r.err;
      ok = expectOut === "" ? r.out.trim() === "" : text.includes(expectOut);
    }
    const verdict = r.code === 2 ? "bloqueado" : r.code === 0 ? "liberado" : `código ${r.code}`;
    console.log(`${ok ? "ok  " : "FALHOU"} [${hookName}] ${title} -> ${verdict}`);
    if (!ok) {
      failed += 1;
      console.log(`      esperado ${expected}${expectOut ? ` com "${expectOut}"` : ""}; stderr: ${r.err.trim()}; stdout: ${r.out.trim()}`);
    }
  }
} finally {
  rmSync(tmp, { recursive: true, force: true });
}
const leftover = existsSync(tmp);
if (leftover) {
  failed += 1;
  console.log(`FALHOU limpeza: ${tmp} ficou no disco`);
}
console.log(`\n${total - failed}/${total} casos ok${leftover ? "" : " (pasta temporária do teste apagada)"}`);
process.exit(failed === 0 ? 0 : 1);
