# Painel do servidor (`arcantia-host`)

Janela do anfitrião sobre `arcantia_server::host::Host`: o mesmo servidor do binário de console, com
interface. Tema e widgets vêm de `arcantia-ui`.

```bash
cargo run -p arcantia-host -- --config config/server.example.toml
```

## Estrutura

| Arquivo | Papel |
|---|---|
| `crates/arcantia-host/src/main.rs` | CLI (`--config`), logs (tela + arquivo diário em `data/logs`), janela |
| `crates/arcantia-host/src/controller.rs` | Task do tokio que é dona do `Host`: recebe `Command`, devolve `Event`. A interface nunca espera o servidor |
| `crates/arcantia-host/src/app.rs` | Abas e estado da interface |
| `crates/arcantia-host/src/players.rs` | Lista de jogadores (busca, ordenação, virtualização, ações por linha) |
| `crates/arcantia-host/src/moderation.rs` | Aba Moderação (aviso, banir/desbanir, convites) e o formulário de banimento |
| `crates/arcantia-host/src/chat.rs` | Aba Chat (consulta das mensagens gravadas) |
| `crates/arcantia-host/src/mods.rs` | Aba Mods e a edição de `[mods] disabled` no `server.toml` |
| `crates/arcantia-host/src/metrics.rs` | Histórico curto das métricas (janela deslizante, taxas por segundo) |
| `crates/arcantia-host/src/settings.rs` | Editor do `server.toml` (preserva comentários; valida antes de gravar) |
| `crates/arcantia-host/src/map_editor/` | Aba **Mapa**: editor do mapa do servidor (lógica pura e testada + `ui/` em egui; ver [Mapa](#mapa)) |
| `crates/arcantia-server/src/admin.rs` | API de administração (`impl Host`) e regras dos convites |
| `crates/arcantia-server/src/db/moderation.rs` | Banco: banimentos e convites (MySQL e memória) |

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
- **Mapa**: editor e construtor do mapa do servidor (seção [Mapa](#mapa) abaixo).
- **Desempenho**: métricas locais de `ServerHandle::metrics()` (jogadores, criaturas/NPCs vivos,
  tick médio/máximo com a linha do orçamento `1000 / tick_rate` ms, datagramas e mensagens por
  segundo, desconexões por fila cheia, tempo no ar) com gráficos dos últimos 10 minutos. Os dados
  ficam só na memória do painel: **sem telemetria**, nada sai da máquina.
- **Configurações**: as opções mais usadas do `server.toml`, incluindo a pasta do mapa (`map_dir`), rates (experiência, saque, spawn),
  curva de níveis, limite de níveis do abate, chat, mods, vida/reaparecimento, IA das
  criaturas, ouro inicial, relógio e clima do mundo. Valem ao reiniciar o servidor.
- **Registro**: log ao vivo.

## Mapa

O mapa do servidor é a **fonte de verdade** do que existe no mundo além do terreno do jogo:
objetos (cenário, portas, baús, textos), teleportes, pontos de viagem rápida, zonas (PvP, área
segura, renascimento), spawns de criaturas/NPCs, regras sobre o que é nativo do jogo (manter,
esconder, atravessável) e pontos de nascimento. O servidor o aplica e o envia aos clientes; o
editor só edita e publica. Formato dos arquivos: [map.md](map.md).

### Arquivos e camadas

- A pasta é `map_dir` do `server.toml` (padrão `mapa/`; editável em **Configurações → Pasta do mapa**).
- O editor grava **só** `mundo.toml` (`arcantia_server::map::EDITOR_FILE`). Os outros `.toml` da pasta são
  camadas escritas à mão: aparecem esmaecidas, com um anel pontilhado, e abrem um inspetor **só de
  leitura** (mostra o TOML e o arquivo de origem; **Trazer uma cópia para o editor** copia com id novo).
- Com o servidor parado, a aba lê a pasta e o `content/` do disco; no ar, usa a pasta e o conteúdo em
  vigor. Ao subir o servidor, a aba relê sozinha se não houver alterações.

### Fluxo de trabalho

1. Abra a aba **Mapa**. O canvas mostra a vista de cima do plano X/Y do jogo (+X para a direita, +Y para
   baixo; o giro cresce no sentido horário). Coordenadas e distâncias aparecem em metros; o arquivo
   guarda centímetros.
2. Crie entradas por **Criar ▾** (barra) ou pelo **clique direito → Criar aqui**. Os ids são gerados
   livres (`porta_1`, `porta_2`...), sem repetir os das outras camadas nem os spawns do `content/`.
3. Ajuste no **Inspetor**: todos os campos de cada tipo (objeto com porta/baú/texto, teleporte, viagem
   rápida, zona, spawn, regra nativa, nascimento). Listas suspensas usam os itens, criaturas e NPCs do
   `content/`; o archetype tem sugestões curadas (conferidas no dump) e as classes vistas na importação.
   - **Teleporte e viagem rápida** seguem o modelo **origem → alcance → destino** ([map.md](map.md#navegação-origem--alcance--destino))
     e o inspetor os mostra em três grupos rotulados: **Origem** (centro da área / marcador, com
     **📍 origem = posição do jogador**), **Alcance** (raio da entrada / raio de descoberta e "liberado para todos")
     e **Destino** (posição + giro na chegada, com **📍 destino = posição do jogador**, que põe também o giro do
     jogador). Na viagem rápida, a caixa **destino próprio** liga o `arrival`; desligada, chega no marcador.
   - **Zona**: o campo **Renascer (destino)** liga o `respawn` e tem o mesmo botão de destino (sem giro: o
     jogador mantém o que tinha). **Nascimento** só tem destino: **Posição** e **Giro**.
4. Mova arrastando (com **Encaixe** opcional, passo em metros) e use as alças da entrada selecionada:
   bolinha = giro (Shift ou encaixe: passos de 15°), quadrado = raio (teleporte, zona circular, regra
   nativa, descoberta da viagem, espalhamento do spawn), canto da zona retangular, ponto de renascer da
   zona e o **destino** (losango dourado) com a bolinha do giro na chegada, no teleporte **e** na viagem
   rápida. Arrastar o losango muda só X/Y (a altura do destino fica). Viagem rápida sem `arrival` chega no
   marcador: o losango aparece ao lado dele e **arrastá-lo cria** o destino (Ctrl+Z desfaz).
5. **Problemas** valida ao vivo com `validate_map` sobre o mapa somado (outras camadas + editor) e o
   conteúdo; clicar num problema seleciona e centraliza a entrada.
6. **💾 Salvar** grava `mundo.toml` (vale no próximo início). Com problemas, pergunta antes: grava, mas
   avisa que o servidor não sobe com um mapa inválido.
7. **Publicar** manda `MapPack::with_editor` ao servidor no ar (`ServerHandle::apply_map`), que valida de
   novo e aplica para quem está online; o resultado (`MapApplied`) ou os erros aparecem em Problemas.
   Bloqueado com problemas ou com o servidor parado. Publicar sem salvar vale até reiniciar;
   **Salvar e publicar** faz os dois.
8. **⟳ Recarregar** relê a pasta (confirma se houver alterações). Fechar o painel com alterações
   não salvas pergunta se quer salvar.

O indicador **● alterações não salvas** compara a revisão do histórico com a gravada: desfazer até o
ponto salvo volta a "salvo". Desfazer/refazer é ilimitado e guarda só o trecho que mudou de cada tipo
(mover um objeto num mapa grande não copia o mapa); digitar num campo vira um passo só.

### Painel lateral

| Aba | O que faz |
|---|---|
| Inspetor | Campos da entrada selecionada; com várias, contagem, altura (Z) de todas, duplicar e apagar |
| Lista | Todas as entradas, com busca (id, nome, classe, criatura) e filtro por tipo; clique centraliza, Shift/Ctrl somam à seleção. Virtualizada |
| Problemas | Validação ao vivo, erros do servidor ao publicar e o último mapa publicado |
| Ao vivo | Jogadores (apelido, posição, giro) e criaturas/NPCs pelo `live_view()` a ~2 Hz enquanto a aba está aberta. Por jogador: Centralizar, Seguir, **Pegar posição** (e giro; no teleporte e na viagem rápida vai para a **origem**) ou só o Z (**Pegar Z**) para a seleção, **Pegar destino** (posição e giro no **destino** da seleção: teleporte, chegada da viagem rápida, que passa a ter `arrival`, ou renascer da zona), Criar aqui (na posição exata do jogador) e **Teleportar ▾**: para o centro da vista (com a altura atual do jogador), para a entrada selecionada (a origem, com o giro dela) ou **para o destino da entrada selecionada** (confere onde o jogador chega). O teleporte do painel chega ao jogo com o motivo "editor do mapa" ([todos os teleportes](map.md#todos-os-teleportes-do-jogo)) |
| Importar | Objetos nativos do jogo em volta de um jogador (abaixo) |
| Fundo | Imagem de fundo local e calibração (abaixo) |

### Camadas e legenda

**Camadas ▾** liga/desliga cada tipo (cenário, porta, baú, texto, teleporte, viagem, zona, spawn, regra
nativa, nascimento), as outras camadas, os nativos importados, jogadores e criaturas ao vivo, a imagem
de fundo e a grade. Cada tipo tem forma e cor próprias (legenda no canto do canvas): teleporte (e viagem
rápida com destino próprio) com seta da origem até o destino; zona verde = segura, vermelha = PvP, azul = sem PvP; regra nativa com o círculo do raio e
✓ (manter), × (esconder) ou ≈ (atravessável); viagem rápida com o raio de descoberta; nascimento padrão
com anel duplo; entrada desativada fica apagada. A escolha fica nas preferências locais.

### Importar do jogo

1. Com o servidor no ar e alguém no jogo (com o mod atualizado), escolha o jogador e o raio (m) e clique
   **Importar objetos em volta do jogador** (`ServerHandle::export_native_map`).
2. O painel mostra o tempo de espera (até 60 s) e os erros: tempo-limite, jogador saiu do servidor ou
   servidor parado. **Cancelar** desiste.
3. Os objetos aparecem na camada **Nativos importados**, com filtro por classe (com contagem) e por nome.
   Com a aba Importar aberta, clique e caixa no mapa selecionam os nativos.
4. **Converter a seleção** em: cenário (mesma classe como archetype, mesma posição, giro e escala),
   porta, baú, ponto de viagem rápida, teleporte, ou regra nativa (classe exata, raio local ajustável:
   esconder, atravessável ou manter). Para objetos, **esconder o original do jogo** cria também uma regra
   "esconder" de 1 m em volta do objeto nativo.

A importação não grava nada sozinha: o que foi convertido entra no histórico como qualquer edição.

### Imagem de fundo

Na aba **Fundo**, informe o caminho de um PNG/JPG **desta máquina** e clique **Carregar**, ou arraste o
arquivo para a janela (imagens maiores que 8192 px são reduzidas na memória). Sem calibração, 1 pixel =
1 m a partir da origem.
**Calibrar com dois pontos**: para cada ponto, **marcar na imagem** (ou clique direito no canvas) e a
coordenada do mundo em metros (o botão 📍 usa a posição de um jogador parado lá); **imagem espelhada**
para mapas com Y para cima. O caminho, a opacidade e a calibração ficam em
`%APPDATA%\arcantia\config\painel-mapa.toml` (uma entrada por pasta de mapa), fora do mapa e do
repositório. Nenhuma imagem é copiada nem enviada.

### Atalhos (canvas, fora de campos de texto)

| Tecla | Ação |
|---|---|
| Clique / arrastar no vazio | Selecionar / caixa de seleção (Shift soma, Ctrl alterna) |
| Arrastar uma entrada | Mover a seleção (encaixa a entrada agarrada na grade, se ligado) |
| Botão do meio, ou Espaço + arrastar | Mover a vista |
| Roda do mouse | Zoom no cursor |
| Clique direito | Criar aqui, colar aqui, mover a seleção para cá, teleportar jogador para cá, copiar coordenadas |
| Del / Backspace | Apagar a seleção |
| Ctrl+C / Ctrl+X / Ctrl+V | Copiar / recortar / colar no cursor (a área de transferência leva o TOML do `mundo.toml`) |
| Ctrl+D | Duplicar |
| Ctrl+Z, Ctrl+Y ou Ctrl+Shift+Z | Desfazer, refazer |
| Setas (Shift = ×10) | Mover a seleção um passo do encaixe (ou 1 m) |
| Ctrl+S | Salvar |
| Ctrl+A | Selecionar tudo o que está visível |
| V / M | Ferramenta selecionar / medir distância (m) |
| G | Liga/desliga o encaixe |
| F / Home | Enquadrar a seleção / tudo |
| Esc | Cancela o arrasto, a ferramenta ou a calibração; senão limpa a seleção |

### Código (`crates/arcantia-host/src/map_editor`)

| Arquivo | Papel |
|---|---|
| `doc.rs` | Tipos de entrada (`Kind`, `Category`, `Ref`, `Entry`), posição/giro, ids únicos (`TakenIds`), entradas novas |
| `history.rs` | `Document`: desfazer/refazer por trechos alterados, junção de edições do mesmo campo, "sujo" |
| `view.rs` | Câmera (tela ↔ mundo, zoom no cursor), grade adaptativa, encaixe, distâncias |
| `select.rs`, `handles.rs` | Clique, caixa, Shift/Ctrl; alças e o que arrastá-las muda |
| `clip.rs` | Copiar/colar/duplicar (também como TOML) |
| `import.rs` | Nativos importados → objeto, porta, baú, viagem, teleporte ou regra |
| `calib.rs` | Calibração por dois pontos (semelhança, com espelhamento) |
| `validate.rs` | Problemas de `validate_map` ligados à entrada (editor ou outra camada) |
| `archetypes.rs` + `archetypes.toml` | Classes sugeridas, conferidas no dump |
| `prefs.rs` | Preferências locais (fundo, encaixe, camadas) |
| `backend.rs` | Lado do controlador: ler/gravar no disco, publicar, ao vivo, teleporte |
| `ui/` | Interface egui (barra, canvas, inspetor, painéis) |

O controlador guarda o `Host` em `Arc` só para a importação (que espera o cliente por até 60 s) rodar
numa task própria sem travar os outros comandos; parar o servidor cancela a importação antes de desligar.

## Convites e cadastro

O cadastro pede código quando o `server.toml` tem `invite_only = true` **ou** um `invite_code`
(`ServerConfig::invite_required`, que liga `invite_required` no status). Nesse caso o portal de contas aceita:

1. o código fixo da configuração, se houver `invite_code` (comparação em tempo constante); ou
2. um convite do painel: o código digitado é normalizado (maiúsculas, sem hífens/espaços),
   vira SHA-256 e é conferido no banco antes do Argon2 (checagem barata); a criação da conta e
   o consumo do convite acontecem **na mesma transação** (`Store::register_with_invite`). Dois
   cadastros simultâneos com o mesmo convite: um entra, o outro recebe "código de convite
   incorreto". Se o nome já existir, o convite continua disponível.

Sem `invite_only` e sem `invite_code`, o cadastro é aberto e os convites são ignorados (a aba avisa isso).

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

## API de administração (`arcantia_server::admin`, `impl Host`)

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
