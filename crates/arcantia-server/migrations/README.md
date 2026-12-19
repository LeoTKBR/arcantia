# Migrações do banco (MySQL)

Aplicadas automaticamente pelo `arcantia-server` ao iniciar (`sqlx::migrate!`, embutidas no binário).

| Arquivo | Conteúdo |
|---|---|
| `0001_contas.sql` | `accounts`: usuário, hash Argon2id, papel, bloqueio por tentativas |
| `0002_sessoes.sql` | `account_sessions`: hash SHA-256 do token, validade, IP cifrado |
| `0003_personagens.sql` | `characters`, `character_presets` (visual), `player_state` (posição) |
| `0004_moderacao.sql` | `account_bans`: banimentos temporários/permanentes |
| `0005_auditoria.sql` | `login_audit`: cadastros/logins (IP cifrado, retenção de 90 dias) |
| `0006_sessoes_de_jogo.sql` | `play_sessions`, `player_stats`: histórico e tempo jogado |
| `0007_saves.sql` | `player_state.save_reason`/`save_count` e `save_log`: histórico de saves (login, logout, autosave, desligamento, manual), podado após `history_retention_days` |
| `0008_progressao.sql` | `character_progress` (XP, nível, abates/mortes em PvP) e `pvp_kills` (registro de cada abate com o modo PvP e o XP concedido) |
| `0009_inventario.sql` | `character_wallet` (ouro) e `character_items` (itens por personagem, na ordem do inventário): saque de criaturas e compras nas lojas |
| `0010_convites.sql` | `invite_codes`: convites de uso único gerados no painel. Guarda só o **SHA-256 do código normalizado** (`code_hash`, único), anotação, validade opcional (`expires_at`), uso (`used_at`, `used_by` → `accounts`, cascata) e revogação (`revoked_at`). Consumido na mesma transação que cria a conta |
| `0011_chat.sql` | `chat_messages`: todas as mensagens do chat global (conta, apelido no momento do envio, texto já limpo, data). Retenção em `[chat] retention_days` (0 = para sempre) |
| `0012_xp_de_abate_64_bits.sql` | `pvp_kills.xp_awarded` em `BIGINT UNSIGNED`: com a diferença entre jogadores e o rate, o valor passa de 32 bits |
| `0013_mods.sql` | `mod_storage`: o que cada mod guarda com `arcantia.storage` (chave → JSON) |
| `0014_pontos_de_viagem.sql` | `character_waypoints`: pontos de viagem rápida do mapa do servidor que cada personagem já descobriu (id do ponto no mapa e data) |

> As migrações 0002 e 0005 chamam o portal de contas de "lobby" nos comentários (nome antigo). Elas não
> foram corrigidas de propósito: mudar um arquivo já aplicado muda o checksum e impede o servidor de
> iniciar (ver regras abaixo).

Regras:

- **Nunca edite uma migração já distribuída**, nem os comentários. O sqlx guarda o checksum de cada
  uma em `_sqlx_migrations` e recusa iniciar se um arquivo aplicado mudar. Crie o próximo número livre (`0015_...sql`).
- O sqlx 0.9 só aceita SQL estático em `query()`: nada de `format!` para montar consultas.
- Datas em `BIGINT` (segundos desde UNIX_EPOCH).
- Dados sensíveis: senha só como hash Argon2id, token de sessão só como SHA-256 e IPs cifrados com
  AES-256-GCM (`src/security/crypto.rs`, chave em `data/keys/master.key`). Nada disso em texto puro.
- Toda tabela nova precisa de chave estrangeira para `accounts` (ou `characters`) com
  `ON DELETE CASCADE`, para que apagar uma conta apague todos os dados dela.
  Exceção: `mod_storage`, que pertence ao mod e não a uma conta (docs/mods.md pede aos autores para não
  guardar dados pessoais).
- Ao adicionar uma tabela, implemente o equivalente em `Store::Memory` (`src/db/mod.rs`, `MemoryDb`),
  usado nos testes sem MySQL. O código de cada domínio fica em `src/db/<domínio>.rs`.
- Teste contra um MySQL real: `ARCANTIA_TEST_MYSQL_URL=mysql://... cargo test -p arcantia-server db::tests`.
