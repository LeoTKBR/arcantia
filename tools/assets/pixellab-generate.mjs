#!/usr/bin/env node
// Gera as artes descritas em assets/pixellab/assets.json com a API do Pixellab.
//
//   node tools/assets/pixellab-generate.mjs            # gera só o que ainda não existe
//   node tools/assets/pixellab-generate.mjs --force    # gera tudo de novo
//   node tools/assets/pixellab-generate.mjs app-icon   # só os nomes indicados
//
// A chave vem de keys/pixellab.env (PIXELLAB_API_TOKEN) e NUNCA é impressa.
// Saída: assets/generated/<nome>.png (fora do git). Revise e copie os aprovados para
// assets/ui/ — é dali que o launcher e o painel do servidor embutem as imagens.

import { mkdirSync, readFileSync, existsSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { ROOT, loadKeys } from "../secrets/load-env.mjs";

const API = "https://api.pixellab.ai/v1/generate-image-pixflux";
const args = process.argv.slice(2);
const force = args.includes("--force");
const only = args.filter((a) => !a.startsWith("--"));

const spec = JSON.parse(readFileSync(join(ROOT, "assets", "pixellab", "assets.json"), "utf8"));
const outDir = join(ROOT, "assets", "generated");
mkdirSync(outDir, { recursive: true });

let token;
try {
  token = loadKeys("pixellab", ["PIXELLAB_API_TOKEN"]).PIXELLAB_API_TOKEN;
} catch (e) {
  console.error(`[pixellab] ${e.message}`);
  process.exit(1);
}

let failures = 0;
for (const asset of spec.assets) {
  if (only.length && !only.includes(asset.name)) continue;
  const out = join(outDir, `${asset.name}.png`);
  if (existsSync(out) && !force) {
    console.log(`= ${asset.name} (já existe)`);
    continue;
  }
  const body = {
    description: asset.description,
    image_size: { width: asset.size[0], height: asset.size[1] },
    no_background: Boolean(asset.no_background),
    ...spec.style,
  };
  try {
    const res = await fetch(API, {
      method: "POST",
      headers: { "Content-Type": "application/json", Authorization: `Bearer ${token}` },
      body: JSON.stringify(body),
    });
    if (!res.ok) {
      // A resposta de erro da API não contém a chave; mostramos só o status e a mensagem.
      const text = (await res.text()).slice(0, 300);
      throw new Error(`HTTP ${res.status}: ${text}`);
    }
    const json = await res.json();
    const b64 = String(json?.image?.base64 ?? "").replace(/^data:image\/\w+;base64,/, "");
    if (!b64) throw new Error("resposta sem imagem");
    writeFileSync(out, Buffer.from(b64, "base64"));
    const usd = json?.usage?.usd;
    console.log(`+ ${asset.name} ${asset.size.join("x")}${usd != null ? ` (US$ ${usd})` : ""}`);
  } catch (e) {
    failures += 1;
    console.error(`! ${asset.name}: ${e.message}`);
  }
}
process.exit(failures ? 1 : 0);
