# arcantia-host — regras específicas

Painel gráfico do servidor (egui) para o **dono**. Usa `arcantia_server::host::Host`/`ServerHandle` e `arcantia-ui`.
Guia do painel: [docs/painel.md](../../docs/painel.md). Editor de mapa: [docs/map.md](../../docs/map.md) e skill
`map-system`.

## Estrutura

- `app.rs`: abas e desenho (thread do egui). `controller.rs`: task do tokio que é dona do servidor; a interface
  manda comandos e recebe `Event`. `settings.rs`: aba Configurações (edita `server.toml` com `toml_edit`).
- Uma aba por arquivo (`players.rs`, `moderation.rs`, `chat.rs`, `mods.rs`, `metrics.rs`, `map_editor/`...).
- Lógica do editor que não desenha (documento, histórico de desfazer, seleção) fica separada da vista e tem testes.

## Regras

- **A interface nunca bloqueia:** nada de `block_on`, banco, disco pesado ou espera pelo mundo na thread do egui.
  Pedido ao servidor = comando ao `controller`, resposta = `Event`. Peça `ctx.request_repaint()` ao chegar dado.
- O painel **não muda estado de jogo direto**: tudo passa pela API do servidor (`ServerHandle`/`admin`), que vira
  `WorldCmd`. Regra de jogo nova mora no servidor, não aqui.
- Listas grandes (jogadores, chat, objetos do mapa) são **virtualizadas** (`show_rows`), pensando em 1000+.
- Configurações: preserve comentários e opções não exibidas; valide com as mesmas regras do servidor antes de gravar.
  Opção nova do `server.toml` aparece aqui (e no modelo e na validação do servidor).
- O editor de mapa grava **só o arquivo do editor** na pasta `mapa/`; os outros arquivos são do dono (só leitura).
- Visual pelo `arcantia-ui` (tema, widgets, artes). Textos em pt-BR. Sem nomes, brasões ou logos oficiais.

## Testes

```bash
cargo test -p arcantia-host
cargo clippy -p arcantia-host --all-targets -- -D warnings
```

Interface não se valida só compilando: abra o painel (`cargo run -p arcantia-host -- --config config/server.example.toml`)
e confira a aba mexida, ou diga no relatório que a tela não foi aberta.
