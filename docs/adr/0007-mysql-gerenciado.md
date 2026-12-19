# ADR 0007 — MySQL gerenciado pelo servidor

- **Status:** aceito
- **Data:** 2026-12-16

## Contexto

Os dados precisam de um banco de verdade: contas, personagens, saves, auditoria e progresso, com
integridade referencial. Mas o dono do servidor não deveria precisar instalar e configurar um MySQL.

## Decisão

- **MySQL 8.4 LTS** como banco, via `sqlx` (migrações embutidas no binário).
- Modo `managed` (padrão): o servidor procura `mysql/bin/mysqld` ao lado do executável. Na primeira
  execução, ele inicializa `data/mysql`, gera senhas aleatórias (`data/mysql/credentials.toml`), cria o
  banco e o usuário e escuta **só em 127.0.0.1**. No Windows, o processo fica num *Job Object*: se o
  servidor cair, o MySQL cai junto.
- Modo `external`: URL de um MySQL existente.
- `build.bat` baixa o MySQL uma vez (`builds/cache/mysql`), reduz ao necessário (servidor, cliente,
  mensagens, licença) e põe em `builds/server/mysql`.
- Os testes usam `Store::Memory`. Com `ARCANTIA_TEST_MYSQL_URL`, os mesmos testes rodam contra um MySQL real.

## Consequências

- O pacote do servidor cresce em torno de 100 MB (MySQL enxuto). É GPLv2: a licença vai junto.
- Backup = pasta `data/` inteira (banco, credenciais, chave mestra).
- sqlx 0.9 só aceita SQL estático: nada de montar consultas com `format!`.
