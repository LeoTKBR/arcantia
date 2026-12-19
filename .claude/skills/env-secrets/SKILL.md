---
name: env-secrets
description: Regras para chaves de API, tokens e arquivos .env do projeto ARCANTIA (pasta keys/). Use SEMPRE que uma tarefa precisar de uma chave/token (Pixellab, GitHub, banco etc.), ao configurar um MCP ou script que dependa de segredo, ou quando alguém pedir para ver, copiar, testar ou "conferir" um .env.
---

# Segredos (.env) — nunca leia os valores

Os segredos do projeto ficam **somente** em `keys/<serviço>.env` (pasta fora do git; o
repositório remoto é público). O agente **nunca** lê, imprime, copia, resume nem "confere" o
conteúdo desses arquivos — nem de nenhum outro `.env`.

Um hook (`.claude/hooks/protect-env.mjs`, registrado em `.claude/settings.json`) bloqueia
`Read`/`Edit`/`Write`/`Grep` em `.env` e `keys/`, comandos de shell que citem esses caminhos,
despejo de variáveis de ambiente (`printenv`, `Get-ChildItem env:`) e expansão de variáveis
`*_TOKEN`/`*_SECRET`/`*_API_KEY`/`*_PASSWORD`. **Não tente contornar o hook** (outro caminho,
codificação, `node -e`, cópia do arquivo...). Se ele bloquear algo legítimo, explique ao
usuário e peça que ele faça a ação.

## Como usar uma chave

Escreva (ou use) um **wrapper** em `tools/secrets/` que:

1. carregue o arquivo com `loadKeys("<serviço>", ["NOME_DA_CHAVE"])` de `tools/secrets/load-env.mjs`;
2. repasse o valor **só ao processo filho**, por variável de ambiente (nunca na linha de comando);
3. nunca imprima o valor, nem em mensagens de erro (`loadKeys` já só cita o nome da chave);
4. execute um comando **fixo** — o wrapper não aceita comando arbitrário vindo de argumentos.

Existentes:

| Wrapper | Chave | Uso |
|---|---|---|
| `tools/secrets/pixellab-mcp.mjs` | `keys/pixellab.env` → `PIXELLAB_API_TOKEN` | servidor MCP `pixellab` (registrado em `.mcp.json`) |
| `tools/assets/pixellab-generate.mjs` | idem | gera as artes de `assets/pixellab/assets.json` em `assets/generated/` |

## Nova chave

1. Peça ao usuário para criar `keys/<serviço>.env` com `NOME=valor` (ele mesmo digita o valor).
2. Crie o wrapper conforme acima e registre-o na tabela.
3. Se for documentar o formato, use um modelo `docs/` ou `*.env.example` **sem valores reais**.

## Nunca

- `cat`/`type`/`Get-Content`/`Read` em `.env` ou `keys/`;
- colocar chave em `.mcp.json`, `settings.json`, código, testes, logs, issues ou commits;
- exportar segredos para o ambiente da sessão (`CLAUDE_ENV_FILE`, `setx`, perfil do shell);
- pedir ao usuário para colar a chave no chat.
