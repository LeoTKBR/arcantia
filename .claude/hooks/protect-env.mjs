#!/usr/bin/env node
// Hook PreToolUse: impede o agente de LER, editar ou sobrescrever arquivos de segredos.
//
// Regra do projeto (CLAUDE.md, skill env-secrets): os valores de arquivos .env e da pasta
// keys/ NUNCA passam pelo contexto do agente. Quem usa as chaves são os wrappers em
// tools/secrets/, que as carregam direto no processo filho (ex.: o MCP do Pixellab).
//
// Entrada: JSON do Claude Code no stdin ({ tool_name, tool_input }).
// Saída: código 2 + mensagem no stderr = chamada bloqueada; código 0 = liberada.

import { readFileSync } from "node:fs";

let input;
try {
  input = JSON.parse(readFileSync(0, "utf8"));
} catch {
  process.exit(0); // entrada inesperada: não interfere
}

const tool = String(input.tool_name ?? "");
const args = input.tool_input ?? {};

// Arquivo .env (qualquer nome: .env, pixellab.env, .env.local), exceto modelos *.env.example.
const ENV_FILE = /(^|[\\/\s"'=:(])[\w.-]*\.env(?![\w.-]*example)(?=$|[\s"'`;|&)<>,])/i;
const ENV_FILE_START = /(^|[\\/\s"'=:(])\.env[\w.-]*/i;
// Pasta de chaves do projeto.
const KEYS_DIR = /(^|[\\/\s"'=:(])keys([\\/]|$|\s|\*)/i;
// Despejo de variáveis de ambiente com segredos.
const ENV_DUMP =
  /\b(printenv|env\s*$|env\s*\||Get-ChildItem\s+env:|gci\s+env:|dir\s+env:|ls\s+env:|set\s*$|set\s*\|)/im;
const SECRET_VAR = /\$(\{)?(env:)?[A-Z0-9_]*(TOKEN|SECRET|API_KEY|PASSWORD)\b/;

function mentionsSecretPath(value) {
  if (typeof value !== "string" || value.length === 0) return false;
  if (/\.env\.example\b/i.test(value) && !ENV_FILE.test(value.replace(/\.env\.example/gi, ""))) {
    return KEYS_DIR.test(value);
  }
  return ENV_FILE.test(value) || ENV_FILE_START.test(value) || KEYS_DIR.test(value);
}

function block(reason) {
  process.stderr.write(
    `Bloqueado pela regra de segredos do projeto: ${reason}\n` +
      "Valores de arquivos .env / keys/ nunca podem ser lidos pelo agente. " +
      "Use os wrappers de tools/secrets/ (veja .claude/skills/env-secrets/SKILL.md) " +
      "ou peça ao usuário para editar o arquivo.\n",
  );
  process.exit(2);
}

const pathFields = ["file_path", "path", "notebook_path", "pattern", "glob"];

switch (tool) {
  case "Read":
  case "Edit":
  case "MultiEdit":
  case "Write":
  case "NotebookEdit":
  case "NotebookRead":
  case "Grep":
    for (const field of pathFields) {
      if (mentionsSecretPath(args[field])) block(`${tool} em ${args[field]}`);
    }
    break;
  case "Bash":
  case "PowerShell": {
    const command = String(args.command ?? "");
    if (mentionsSecretPath(command)) block("o comando acessa um arquivo .env ou a pasta keys/");
    if (ENV_DUMP.test(command)) block("o comando listaria variáveis de ambiente");
    if (SECRET_VAR.test(command)) block("o comando expande uma variável de segredo");
    break;
  }
  default:
    break;
}
process.exit(0);
