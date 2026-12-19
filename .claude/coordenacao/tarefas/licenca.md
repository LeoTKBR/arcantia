# Tarefa: licenca (licença de código aberto, termos de uso e aviso legal)

Pedido do dono (resumo fiel): termos de uso e licença dizendo que o ARCANTIA **não é o cliente do jogo**; é apenas o mod
que permite customizar e criar um servidor em cima do Hogwarts Legacy. Ele gera todo o ecossistema de gerenciamento do
servidor sobre a estrutura do cliente do jogo, projetado para interagir com o **jogo oficial que o usuário já tem**.
É uma base **open source**: qualquer um pode fazer fork, baixar e construir algo em cima. É **totalmente gratuito** e
só quer apoiar e dar ferramentas para a comunidade hospedar e desenvolver servidores **privados ou públicos** para
jogar com os amigos, transformando o jogo num multiplayer profundo, com muita customização e liberdade para
desenvolver qualquer ideia.

## Entregas

1. `LICENSE-MIT` e `LICENSE-APACHE`: textos padrão, íntegros, coerentes com `license = "MIT OR Apache-2.0"` do
   `Cargo.toml`. Titular: "Os contribuidores do ARCANTIA" (sem nome pessoal, e-mail ou dado privado).
2. `TERMOS-DE-USO.md` (pt-BR, com resumo em inglês no fim).
3. `AVISO-LEGAL.md`: marcas, sem afiliação, nada do jogo no repositório.
4. Seção "Licença e termos" no `README.md`, só ela, com links.

O que pôr no conteúdo está descrito no prompt do agente e no [quadro](../quadro.md).

## Restrições

- Agente não faz commit; o coordenador faz o commit **só desses arquivos** e o push.
- Inclusão nos pacotes (`build.bat`/`build.sh`/LEIA-ME) é pedida no quadro (área servidor-mapa/coordenador).
