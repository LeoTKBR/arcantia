// Carrega keys/<nome>.env SEM imprimir nada. Uso exclusivo dos wrappers deste diretório.
//
// Formato aceito: linhas `CHAVE=valor` (aspas opcionais, `export` opcional, `#` comenta).
// Nunca registre, imprima ou devolva os valores para quem chamou o wrapper.

import { readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

export const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..", "..");

export function parseEnv(text) {
  const out = {};
  for (const raw of text.split(/\r?\n/)) {
    const line = raw.trim();
    if (!line || line.startsWith("#")) continue;
    const m = /^(?:export\s+)?([A-Za-z_][A-Za-z0-9_]*)\s*=\s*(.*)$/.exec(line);
    if (!m) continue;
    let value = m[2].trim();
    if ((value.startsWith('"') && value.endsWith('"')) || (value.startsWith("'") && value.endsWith("'"))) {
      value = value.slice(1, -1);
    }
    out[m[1]] = value;
  }
  return out;
}

/** Lê keys/<name>.env e exige as chaves pedidas. Erros nunca incluem valores. */
export function loadKeys(name, required = []) {
  const file = join(ROOT, "keys", `${name}.env`);
  let vars;
  try {
    vars = parseEnv(readFileSync(file, "utf8"));
  } catch {
    throw new Error(`arquivo de chaves ausente: keys/${name}.env`);
  }
  for (const key of required) {
    if (!vars[key]) throw new Error(`keys/${name}.env não define ${key}`);
  }
  return vars;
}
