# ADR 0015 — Mods do servidor em JavaScript

- **Status:** aceito
- **Data:** 2026-12-17

## Contexto

Donos de servidor querem comandos, eventos e regras próprias sem recompilar. Existe um ecossistema de recursos
em JavaScript para outra plataforma multiplayer do jogo, com manifesto `package.json`; parte dos donos vai querer
aproveitar scripts que já tem. As licenças desses recursos e das tipagens deles, em geral, não são abertas.

## Decisão

1. **QuickJS (`rquickjs`), um runtime por mod.** Compila junto com o servidor no Windows e no Linux, tem limite de
   memória e de pilha e deixa interromper um script no meio. O script só enxerga o que entregamos: sem disco, rede
   ou processos. Os arquivos do mod vão para a memória ao carregar.
2. **Uma thread só para os mods.** O mundo entrega eventos com `try_send` num canal limitado e conta os
   descartes; nunca espera. Os mods fazem pedidos por `WorldCmd::Mod` e esperam a resposta, então o script lê e
   muda o mundo em linha reta, sem `await`. Como a espera é só num sentido, não há impasse.
3. **O chat espera o mod, o mundo não.** Com alguém ouvindo, a mensagem fica numa fila do ator até a decisão
   voltar como comando, por no máximo 0,5 s, e sai na ordem. Sem resposta, passa: um mod travado não cala o
   servidor. Os outros eventos são avisos do que já aconteceu.
4. **O mundo confere os pedidos** como qualquer entrada de fora: limites, itens e criaturas que existem, texto com
   as regras do chat, fila de saída do jogador com folga.
5. **Permissões declaradas no `mod.toml`** e limitadas pelo dono. Ler é livre; mudar ou falar exige permissão.
6. **Erro é do mod.** Tempo, memória, exceção ou pânico do motor viram registro e contagem; N eventos seguidos com
   erro suspendem. Servidor e outros mods seguem.
7. **`arcantia.storage` no banco**, numa tabela nova, com cópia em memória na thread dos mods e gravação por uma fila
   própria (não atrasa os saves).
8. **API própria (`arcantia`)**, e **leitor compatível** de `package.json` com bloco `mafiahub` escrito do zero sobre
   ela: só os nomes mais usados em scripts de servidor, erro claro para o resto, desligado por padrão e sem
   permissão nenhuma até o dono dar. Nenhum código, comentário ou tipagem de terceiros entra no repositório.

## Alternativas

- **V8 (`deno_core`)**: mais rápido, mas o binário cresce dezenas de MB e a compilação fica bem mais pesada. O
  trabalho aqui é responder a eventos, não calcular.
- **Lua ou WASM**: não leem os scripts existentes; WASM exige uma cadeia de compilação de quem só quer um comando.
- **Node.js ao lado**: sem isolamento real, e mais um programa para distribuir.
- **Rodar dentro do ator do mundo**: um laço infinito pararia o servidor por todo o limite de tempo, a cada evento.

## Consequências

- Um mod lento atrasa os outros mods, não o jogo. Se a fila encher, eventos se perdem e o painel mostra.
- Só existe o que o servidor já sabe fazer. Teleporte, interface e scripts no cliente precisam de mudança de
  protocolo e do mod do jogo. O protocolo não mudou (v4).
- O motor é código C dentro do processo do servidor: uma falha nele derruba tudo. Por isso só o dono instala mods,
  e nada do que o jogador envia é executado.
- Distribuir ou recomendar recursos de terceiros fica fora do projeto; a licença de cada um é responsabilidade de
  quem instala.
