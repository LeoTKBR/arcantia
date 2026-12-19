# sdk/ — dump do jogo (somente leitura)

- **Nunca edite, reformate, renomeie ou apague** nada em `headers-1613387/` (em uso), `headers/` (antigo, para
  consulta: `--headers sdk/headers`) ou `dumps/`. São a fonte da verdade do gerador.
- Única coisa editável aqui: `bindings.toml` (o que é exposto ao Rust). Depois de editar: `cargo sdk-gen`.
- `dumps/*.txt` têm até 50 MB cada: nunca leia inteiros. Use Grep com padrão específico e `head_limit`.
- Prefira as ferramentas do gerador às buscas brutas:
  - `cargo sdk-inspect <Classe>` → classe + herança + offsets (`--functions` para funções, `--own` sem herança)
  - `cargo run -p arcantia-sdk-gen -- find <regex> --members` → tipos, campos e funções
- Endereços `@ game+0x...` não são confiáveis. Funções são resolvidas por nome em runtime.
- Formato dos headers e do gerador: [docs/sdk.md](../docs/sdk.md).
