---
name: server-db
description: Banco do servidor ARCANTIA (MySQL via sqlx 0.9 e o equivalente em memória). Use ao criar tabela, coluna ou índice, ao gravar ou consultar dado novo de conta/personagem/progresso/mod, ao mexer em crates/arcantia-server/migrations ou src/db/, ou ao guardar algo sensível (senha, token, IP, convite).
---

# Banco do servidor (`crates/arcantia-server/src/db`, `migrations/`)

O servidor é a fonte de verdade: conta, personagem, posição, XP, inventário e o que os mods guardam vêm do
banco. Há dois bancos com a mesma API (`Store`):

| Variante | Quando | Onde |
|---|---|---|
| `Store::MySql(pool)` | produção (`mode = "managed"`, o padrão, ou MySQL externo) | SQL em `src/db/<domínio>.rs` |
| `Store::Memory(Arc<Mutex<MemoryDb>>)` | testes e servidor de teste (`mode = "memory"`) | `MemoryDb` em `src/db/mod.rs` |

Regras completas: [crates/arcantia-server/migrations/README.md](../../../crates/arcantia-server/migrations/README.md).

## Regras que não se negociam

1. **Migração aplicada nunca se edita**, nem comentário, nem espaço. O sqlx guarda o checksum em
   `_sqlx_migrations` e o servidor do dono **não inicia** se um arquivo aplicado mudar. O hook `guard.mjs`
   bloqueia `Edit`/`Write` em migração que já está no git. Mudança de esquema = arquivo novo com o próximo
   número livre (hoje `0015_<nome-em-pt>.sql`; confira com `ls crates/arcantia-server/migrations`).
2. **SQL estático.** `sqlx::query("...")` com literal; nada de `format!`/concatenação para montar consulta
   (o sqlx 0.9 recusa, e seria injeção). Variação vira `.bind(...)` ou consultas separadas.
3. **Toda tabela nova tem equivalente em `MemoryDb`** e os dois braços (`Self::MySql` / `Self::Memory`) em
   cada método do `Store`. Sem isso os testes e o servidor de teste quebram ou mentem.
4. **Apagar a conta apaga tudo dela:** chave estrangeira para `accounts` (ou `characters`) com
   `ON DELETE CASCADE`. Única exceção: `mod_storage` (pertence ao mod, não à conta).
5. **Dado sensível nunca em texto puro:**
   - senha: só hash Argon2id (`security/auth.rs`, `hash_password`);
   - token de sessão e código de convite: só SHA-256;
   - IP: cifrado com AES-256-GCM (`security/crypto.rs`, `DataKey::seal_ip`/`open_ip`, com um `context`
     próprio por uso). A chave mestra fica em `data/keys/master.key` do servidor do dono: nunca a leia,
     copie ou imprima, nem a de testes.
6. **IO de banco fora do ator.** O `World` não espera o banco: ele manda `PersistCmd`
   (`world/mod.rs`) e o `persist_loop` (`lib.rs`) grava. Leitura que o mundo precisa chega de volta como
   `WorldCmd`. Não chame `Store` de dentro de `world/`.
7. Datas em `BIGINT` (segundos desde UNIX_EPOCH; `ts()`/`opt_ts()` convertem). Enums do protocolo viram
   códigos numéricos estáveis (ex.: `house_code`/`house_from`): **nunca renumere** um código já gravado.

## Receita: dado novo persistido

1. **Migração** `crates/arcantia-server/migrations/00NN_<nome>.sql` (comentários em pt-BR):
   ```sql
   -- 0015: títulos conquistados (exemplo). Diga para que serve e de onde vem cada dado.

   CREATE TABLE character_titles (
       account_id BIGINT UNSIGNED NOT NULL,
       title      VARCHAR(64)     NOT NULL COMMENT 'Id do título no content/',
       earned_at  BIGINT          NOT NULL,
       PRIMARY KEY (account_id, title),
       CONSTRAINT fk_titles_account FOREIGN KEY (account_id)
           REFERENCES accounts (id) ON DELETE CASCADE
   ) ENGINE = InnoDB DEFAULT CHARSET = utf8mb4 COLLATE = utf8mb4_bin;
   ```
   Siga o estilo das vizinhas (ex.: `0011_chat.sql`): `accounts.id` é `BIGINT UNSIGNED`, `COMMENT` nas
   colunas não óbvias, índices nomeados `ix_*` e FKs `fk_*`.
2. **Linha na tabela** do `migrations/README.md` (o README não é migração: pode editar).
3. **Código** em `src/db/<domínio>.rs` (arquivo novo = `mod <domínio>;` em `db/mod.rs`), no padrão de
   `db/chat.rs`: `impl Store { pub async fn ... -> StoreResult<...> { match self { Self::MySql(pool) => ...,
   Self::Memory(db) => { let mut db = lock(db); ... } } } }`. Várias escritas que andam juntas vão numa
   transação (`pool.begin()` … `tx.commit()`).
4. **`MemoryDb`**: campo novo em `src/db/mod.rs` com o mesmo comportamento (unicidade, ordem, cascata ao
   apagar a conta, se a API apaga contas).
5. **Teste** em `src/db/tests.rs` dentro de `exercise(store)`: assim ele roda contra a memória sempre e
   contra MySQL real quando `ARCANTIA_TEST_MYSQL_URL` existe. Só teste comportamento novo.
6. **Ligação com o mundo**: variante nova em `PersistCmd` + braço no `persist_loop`; para carregar no login,
   siga o caminho de `progress`/`inventory` (carrega fora do ator e entrega ao mundo por comando).
7. Opção nova de retenção/limpeza no `server.toml`? Siga a regra de configuração do `CLAUDE.md` (modelo
   comentado + validação + painel).

## Validar

```bash
cargo fmt --all
cargo clippy -p arcantia-server --all-targets -- -D warnings
cargo test -p arcantia-server                      # memória (sempre)
ARCANTIA_TEST_MYSQL_URL=mysql://usuario:senha@127.0.0.1:3307/arcantia_test cargo test -p arcantia-server db::tests
ARCANTIA_TEST_MANAGED_MYSQL=1 cargo test -p arcantia-server managed   # sobe/desliga o mysqld gerenciado
```

- O teste com MySQL real é o único que prova a migração (sintaxe, FK, tipos). Sem um MySQL de teste à mão,
  diga no relatório: "migração não aplicada contra MySQL real".
- Use um banco **de teste**, nunca o do dono (`builds\server\data`). Credenciais não vão para arquivo
  versionado nem para o relatório.
- `arcantia-host` depende do servidor: se a API do `Store` usada pelo painel mudou, rode `cargo test -p arcantia-host`.

## Armadilhas

- Renomear/remover coluna = migração nova (`ALTER TABLE`), e o código precisa aceitar os dois estados só se
  houver janela de atualização; em geral o servidor migra ao iniciar, então basta o novo.
- `u64` em coluna com sinal: use `ts()`; valores que passam de 32 bits pedem `BIGINT UNSIGNED`
  (foi preciso corrigir em `0012_xp_de_abate_64_bits.sql`).
- Consulta que lista muito (chat, auditoria): pagine (`before_id` + `limit`) e apague em lotes
  (`PURGE_BATCH`), para não segurar a tabela.
- Mod do servidor guarda dados com `arcantia.storage` (`mod_storage`), não com tabela própria: ver a skill
  `server-mods`.

## Checklist de pronto

- [ ] Migração nova (nenhuma antiga tocada), com FK e cascata (ou justificativa como `mod_storage`).
- [ ] `migrations/README.md` atualizado.
- [ ] Braços MySQL **e** memória; `MemoryDb` com o mesmo comportamento.
- [ ] Sensível com hash/cifra; nada de IP, e-mail ou token em log.
- [ ] Escrita via `PersistCmd`, sem banco dentro do ator.
- [ ] fmt, clippy e `cargo test -p arcantia-server` ok; MySQL real testado ou declarado como não testado.
