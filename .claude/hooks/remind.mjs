#!/usr/bin/env node
// Hook PostToolUse (Edit/MultiEdit/Write): lembretes do que costuma ser esquecido ao mexer em
// arquivos-chave. NUNCA bloqueia: devolve `additionalContext` (o modelo vê junto do resultado da
// ferramenta). Cada lembrete aparece uma vez por sessão, para não virar ruído.
// Também anota os .rs que a sessão (ou o subagente) editou: o hook de Stop confere só esses.
//
// Entrada: JSON do Claude Code no stdin ({ session_id, agent_id?, tool_name, tool_input }).
// Saída: JSON em stdout com hookSpecificOutput.additionalContext, código 0.
// Testes: node .claude/hooks/test-hooks.mjs

import { readFileSync } from "node:fs";
import { agentKey, loadState, saveState } from "./state.mjs";

let input;
try {
  input = JSON.parse(readFileSync(0, "utf8"));
} catch {
  process.exit(0);
}

const args = input.tool_input ?? {};
const file = String(args.file_path ?? args.notebook_path ?? "").replace(/\\/g, "/");
if (!file) process.exit(0);

const RULES = [
  {
    id: "protocol",
    test: /(^|\/)crates\/arcantia-protocol\/src\/(messages|world_map)\.rs$/,
    text:
      "Protocolo: variante nova só no FIM do enum (postcard usa o índice); reordenar, remover ou mudar " +
      "campos é incompatível ⇒ PROTOCOL_VERSION + docs/protocol.md + teste de roundtrip/tamanho em " +
      "codec.rs; o servidor revalida tudo (validate.rs). Mensagem nova do servidor ⇒ braço no match " +
      "de crates/arcantia-mod/src/runtime/mod.rs. Skill: protocol-change.",
  },
  {
    id: "bindings",
    test: /(^|\/)sdk\/bindings\.toml$/,
    text:
      "bindings.toml mudou: rode `cargo sdk-gen` e faça commit do crates/arcantia-sdk/src/generated.rs junto " +
      "(`cargo sdk-check` confere). Cada entrada com um comentário dizendo para quê. Skill: sdk-dump.",
  },
  {
    id: "unsafe",
    test: /(^|\/)crates\/arcantia-mod\/src\/(ue|game\/ue_bridge)\//,
    text:
      "Código que toca a memória do jogo: todo `unsafe` com `// SAFETY:`; escrita, spawn e ProcessEvent só na " +
      "game thread (`run_on_game_thread`, ≤ 1 ms por tick, sem buscas no GObjects lá dentro); função do jogo " +
      "nova em REQUIRED_FUNCTIONS (cache e autoteste); nada de destruir atores nativos. Isto só está pronto " +
      "depois de testado no jogo real: até lá, diga \"compila, mas não foi validado no jogo\". " +
      "Skills: client-mod, game-testing.",
  },
  {
    id: "server-config",
    test: /(^|\/)config\/server\.example\.toml$/,
    text:
      "Opção nova no server.toml ⇒ campo e validação em crates/arcantia-server/src/config.rs, comentário pt-BR " +
      "no modelo e controle no painel (crates/arcantia-host/src/settings.rs, testes de roundtrip lá).",
  },
  {
    id: "mods-api",
    test: /(^|\/)crates\/arcantia-server\/src\/mods\/js\/api\.js$/,
    text:
      "Função nova na API dos mods = api.js + operação em mods/manager.rs (com permissão, se muda algo) + " +
      "ModAction conferido em world/mods.rs + docs/mods.md. Script nunca recebe IP, e-mail ou token. " +
      "Skill: server-mods.",
  },
  {
    id: "migration",
    test: /(^|\/)crates\/arcantia-server\/migrations\/[^/]+\.sql$/,
    text:
      "Migração nova: SQL estático (sqlx 0.9), FK com ON DELETE CASCADE para accounts/characters, dado " +
      "sensível cifrado ou com hash, equivalente em MemoryDb (src/db/mod.rs) e linha no README das " +
      "migrações. Depois de commitada, nunca mais se edita. Skill: server-db.",
  },
  {
    // Soma-se aos lembretes acima na mesma mensagem (api.js e messages.rs têm os dois).
    id: "instructions",
    test:
      /(^|\/)(crates\/arcantia-server\/src\/mods\/js\/api\.js|config\/content\/.+|crates\/arcantia-server\/src\/map\/model\.rs|crates\/arcantia-server\/src\/content\/.+|crates\/arcantia-protocol\/src\/messages\.rs)$/,
    text:
      "Atualize o INSTRUCTIONS.md se mudou o que o dono pode criar (conteúdo, mapa, API arcantia.*, o que o " +
      "servidor muda no cliente): seção do sistema com exemplo que valida, tabela \"Quero fazer X\" e " +
      "\"Ainda não é possível\".",
  },
];

// Subagentes lançados pelo coordenador têm o MESMO session_id dele; o agent_id os separa.
const state = loadState(input.session_id);
const key = agentKey(input);
let dirty = false;

// .rs editado por esta sessão/agente (o Stop confere a formatação só desses).
if (file.endsWith(".rs")) {
  const list = Array.isArray(state.rs[key]) ? state.rs[key] : [];
  if (!list.includes(file)) {
    list.push(file);
    state.rs[key] = list.slice(-500);
    dirty = true;
  }
}

// Lembretes: uma vez por agente por regra (cada agente precisa ver o seu).
const seen = typeof state.seen[key] === "object" && state.seen[key] !== null ? state.seen[key] : {};
const fresh = RULES.filter((r) => r.test.test(file) && !seen[r.id]);
for (const r of fresh) {
  seen[r.id] = true;
  dirty = true;
}
state.seen[key] = seen;
if (dirty) saveState(input.session_id, state);
if (fresh.length === 0) process.exit(0);

process.stdout.write(
  JSON.stringify({
    hookSpecificOutput: {
      hookEventName: "PostToolUse",
      additionalContext: `Lembrete do projeto ARCANTIA: ${fresh.map((r) => r.text).join(" | ")}`,
    },
  }),
);
process.exit(0);
