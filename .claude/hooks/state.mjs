// Estado por sessão dos hooks (não é um hook): lembretes já mostrados e arquivos .rs editados.
//
// Um arquivo JSON por sessão em %TEMP%\claude-arcantia-hooks\<sessão>.json (ou na pasta de
// ARCANTIA_HOOKS_STATE_DIR, que os testes usam para não deixar sobra). Pode ser apagado a qualquer hora:
// sem estado, um lembrete pode repetir e o Stop não confere nada, o que não faz mal.
//
// Formato: { "seen": { "<agente>": { "<regra>": true } }, "rs": { "<agente>": ["E:/.../arquivo.rs", ...] } }
// "<agente>" é o agent_id do subagente ("" = a sessão principal). Subagentes têm o mesmo session_id do
// coordenador; separar por agente faz cada um ver os seus lembretes e o Stop da sessão principal conferir
// só o que ELA editou, nunca o arquivo pela metade de outro agente.

import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

export function stateDir() {
  return process.env.ARCANTIA_HOOKS_STATE_DIR || join(tmpdir(), "claude-arcantia-hooks");
}

function stateFile(sessionId) {
  const session = String(sessionId ?? "").replace(/[^\w-]/g, "");
  return session ? join(stateDir(), `${session}.json`) : null;
}

export function loadState(sessionId) {
  const file = stateFile(sessionId);
  let state = {};
  if (file) {
    try {
      state = JSON.parse(readFileSync(file, "utf8"));
    } catch {
      state = {};
    }
  }
  if (typeof state !== "object" || state === null) state = {};
  if (typeof state.seen !== "object" || state.seen === null) state.seen = {};
  if (typeof state.rs !== "object" || state.rs === null) state.rs = {};
  return state;
}

export function saveState(sessionId, state) {
  const file = stateFile(sessionId);
  if (!file) return;
  try {
    mkdirSync(stateDir(), { recursive: true });
    writeFileSync(file, JSON.stringify(state));
  } catch {
    // sem estado: o lembrete pode repetir, o que não faz mal
  }
}

/** Chave do agente: o agent_id do subagente, ou "" na sessão principal. */
export function agentKey(input) {
  return String(input.agent_id ?? "");
}
