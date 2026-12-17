#!/usr/bin/env node
// Servidor MCP do Pixellab para o Claude Code (registrado em .mcp.json).
//
// Lê PIXELLAB_API_TOKEN de keys/pixellab.env e repassa ao `mcp-remote` por variável de
// ambiente do processo filho: o token nunca aparece na linha de comando, em logs ou no
// contexto do agente.

import { spawn } from "node:child_process";
import { loadKeys } from "./load-env.mjs";

const PIXELLAB_MCP_URL = "https://api.pixellab.ai/mcp";

let keys;
try {
  keys = loadKeys("pixellab", ["PIXELLAB_API_TOKEN"]);
} catch (e) {
  process.stderr.write(`[pixellab-mcp] ${e.message}\n`);
  process.exit(1);
}

const child = spawn(
  "npx",
  ["-y", "mcp-remote@latest", PIXELLAB_MCP_URL, "--header", "Authorization:${PIXELLAB_AUTH}"],
  {
    stdio: "inherit",
    shell: process.platform === "win32",
    env: { ...process.env, PIXELLAB_AUTH: `Bearer ${keys.PIXELLAB_API_TOKEN}` },
  },
);
child.on("exit", (code) => process.exit(code ?? 1));
for (const sig of ["SIGINT", "SIGTERM"]) process.on(sig, () => child.kill(sig));
