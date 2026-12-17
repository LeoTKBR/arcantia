# Painel do servidor (`hlmp-host`)

Janela do anfitrião sobre `hlmp_server::host::Host`: o mesmo servidor do binário de console, com
interface. Tema e widgets vêm de `hlmp-ui`.

```bash
cargo run -p hlmp-host -- --config config/server.example.toml
```

## Estrutura

| Arquivo | Papel |
|---|---|
| `crates/hlmp-host/src/main.rs` | CLI (`--config`), logs (tela + arquivo diário em `data/logs`), janela |
| `crates/hlmp-host/src/controller.rs` | Task do tokio que é dona do `Host`: recebe `Command`, devolve `Event`. A interface nunca espera o servidor |
| `crates/hlmp-host/src/app.rs` | Abas e estado da interface |
| `crates/hlmp-host/src/players.rs` | Lista de jogadores (busca, ordenação, virtualização, ações por linha) |
| `crates/hlmp-host/src/moderation.rs` | Aba Moderação (aviso, banir/desbanir, convites) e o formulário de banimento |
| `crates/hlmp-host/src/chat.rs` | Aba Chat (consulta das mensagens gravadas) |
| `crates/hlmp-host/src/mods.rs` | Aba Mods e a edição de `[mods] disabled` no `server.toml` |
| `crates/hlmp-host/src/metrics.rs` | Histórico curto das métricas (janela deslizante, taxas por segundo) |
| `crates/hlmp-host/src/settings.rs` | Editor do `server.toml` (preserva comentários; valida antes de gravar) |
| `crates/hlmp-server/src/admin.rs` | API de administração (`impl Host`) e regras dos convites |
| `crates/hlmp-server/src/db/moderation.rs` | Banco: banimentos e convites (MySQL e memória) |

## Abas

- **Painel**: iniciar/parar, saves ("Salvar todos agora") e **Como entrar**:
  - o endereço para divulgar e de onde ele funciona (internet, VPN ou só a rede local), e os outros endereços;
  - a situação da rede. "Aberto" só aparece com prova: o endereço respondeu ao teste ou alguém de fora entrou;
  - **O que fazer**, com os números desta rede (página do roteador, porta, IP da máquina);
  - **Verificar de novo** e **Abrir página do roteador**. A verificação também se repete sozinha
    ([ADR 0014](adr/0014-como-chegar-no-servidor.md)).
- **Jogadores**: lista preparada para 1000+ jogadores.
  - Atualiza a cada 2 s pelo controlador; filtro e ordenação só são refeitos quando a lista, a
    busca ou a ordenação mudam (nada é ordenado a cada quadro).
  - Desenho virtualizado com `ScrollArea::show_rows`: só as linhas visíveis são desenhadas.
  - Busca por apelido (sem diferenciar maiúsculas); ordenação clicando em Bruxo, Casa ou Online há
    (clicar de novo inverte).
  - Ações por linha: **Expulsar** (pode voltar) e **Banir** (abre uma janela com motivo e duração).
- **Moderação**:
  - **Aviso global**: texto com as mesmas regras do chat (até 256 caracteres), enviado a todos os
    jogadores online (`ServerMessage::Notice`).
  - **Banir conta** por nome de usuário (online ou não), com motivo obrigatório e duração
    (permanente ou N minutos/horas/dias). Banir revoga as sessões de login e expulsa o jogador se
    ele estiver online, mostrando o motivo.
  - **Banimentos ativos** com **Desbanir** (revoga os banimentos em vigor da conta).
  - **Convites de uso único**: anotação opcional ("para quem é") e validade opcional em dias. O
    código (`XXXX-XXXX-XXXX`) aparece **uma única vez**: o banco guarda só o SHA-256 do código
    normalizado. A lista mostra situação (disponível, usado, vencido, revogado), quem usou e
    permite revogar os disponíveis.
- **Chat**: registro do chat global gravado no banco, com busca por conta e páginas mais antigas. Aberta
  sem filtro, atualiza sozinha a cada 3 s.
- **Mods** ([mods.md](mods.md)): o que está instalado, estado, permissões, comandos e o último erro de cada um.
  Ligar e desligar vale na hora e fica gravado em `[mods] disabled`; **Recarregar** lê os arquivos de novo. Com
  o servidor parado, a lista vem da pasta, sem executar nada.
- **Desempenho**: métricas locais de `ServerHandle::metrics()` (jogadores, criaturas/NPCs vivos,
  tick médio/máximo com a linha do orçamento `1000 / tick_rate` ms, datagramas e mensagens por
  segundo, desconexões por fila cheia, tempo no ar) com gráficos dos últimos 10 minutos. Os dados
  ficam só na memória do painel: **sem telemetria**, nada sai da máquina.
- **Configurações**: as opções mais usadas do `server.toml`, incluindo rates (experiência, saque, spawn),
  curva de níveis, limite de níveis do abate, chat, mods, vida/reaparecimento, IA das
  criaturas, ouro inicial, relógio e clima do mundo. Valem ao reiniciar o servidor.
- **Registro**: log ao vivo.

## Convites e cadastro

O cadastro só pede código quando o `server.toml` tem `invite_code` (é isso que liga
`invite_required` no status). Nesse caso o portal de contas aceita:

1. o código fixo da configuração (comparação em tempo constante); ou
2. um convite do painel: o código digitado é normalizado (maiúsculas, sem hífens/espaços),
   vira SHA-256 e é conferido no banco antes do Argon2 (checagem barata); a criação da conta e
   o consumo do convite acontecem **na mesma transação** (`Store::register_with_invite`). Dois
   cadastros simultâneos com o mesmo convite: um entra, o outro recebe "código de convite
   incorreto". Se o nome já existir, o convite continua disponível.

Com o cadastro aberto sem código, os convites são ignorados (a aba avisa isso).

## Tabela `invite_codes` (migração 0010)

| Coluna | Conteúdo |
|---|---|
| `id` | chave |
| `code_hash` | `BINARY(32)`, SHA-256 do código normalizado (único). Nunca o código |
| `label` | anotação do administrador (até 64) |
| `created_by` | `"painel"` |
| `created_at`, `expires_at` | segundos UNIX; `expires_at NULL` = sem validade |
| `used_at`, `used_by` | uso único: quando e qual conta (FK `accounts`, `ON DELETE CASCADE`) |
| `revoked_at` | revogado pelo painel |

## API de administração (`hlmp_server::admin`, `impl Host`)

| Método | O que faz |
|---|---|
| `ban_username(nome, motivo, duração)` | Bane pelo nome de usuário |
| `ban_account(account_id, nome, motivo, duração)` | Bane pelo id (lista de jogadores) |
| `unban_account(account_id)` | Revoga os banimentos em vigor |
| `active_bans()` | Banimentos em vigor (até 500, mais recentes primeiro) |
| `broadcast_notice(texto)` | Aviso a todos os online |
| `create_invite(anotação, validade)` | Gera convite; devolve o código em claro uma única vez |
| `invites()` / `revoke_invite(id)` | Lista (até 500) / revoga um convite não usado |
| `chat_log(conta, antes_de)` | Mensagens do chat gravadas, das mais novas para as mais antigas (conta vazia = todas) |
| `invite_required()` | Se o cadastro exige código |

Todas as ações ficam no log (`tracing`) sem o código do convite.
