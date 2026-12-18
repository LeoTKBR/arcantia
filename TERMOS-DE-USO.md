# Termos de uso do HLMP

**Versão 1.0, de 17/12/2026.**

Estes termos explicam o que é o HLMP (Hogwarts Legacy Multiplayer), o que ele faz e não faz, e as
responsabilidades de quem o usa, hospeda um servidor ou cria algo a partir dele. Baixar, compilar, instalar,
executar ou redistribuir qualquer parte do HLMP significa que você leu e aceitou estes termos.

O código é licenciado sob a [Licença MIT](LICENSE-MIT) **ou** a [Licença Apache 2.0](LICENSE-APACHE), à sua
escolha. Estes termos não retiram nenhum direito que essas licenças concedem sobre o código. Eles descrevem o
projeto, deixam claro o que ele não é e lembram obrigações que já existem por lei e pelos termos do jogo, que
valem com ou sem estes termos. Em caso de conflito sobre direitos de uso, cópia, modificação ou distribuição do
código, prevalece a licença escolhida.

## 1. O que é o HLMP

1.1. O HLMP é um **mod** e um conjunto de ferramentas que criam e gerenciam servidores multiplayer sobre o jogo
Hogwarts Legacy. São quatro peças:

- **servidor dedicado** (`hlmp-server`): o mundo compartilhado, as contas, os personagens, as regras, o
  combate, o conteúdo e os mods do servidor;
- **painel do servidor** (`hlmp-host`): a interface gráfica com que o dono do servidor o inicia, configura,
  modera e acompanha;
- **launcher** (`hlmp-launcher`): o programa do jogador para criar a conta e o personagem, abrir o jogo pela
  loja e ativar o mod;
- **mod do cliente** (`hlmp_mod.dll`): o componente carregado dentro do jogo que o jogador já tem instalado,
  para que esse jogo se conecte ao servidor escolhido.

1.2. Juntas, essas peças formam o ecossistema de gerenciamento do servidor, construído **sobre a estrutura do
cliente do jogo**. O HLMP foi projetado e desenvolvido para **interagir com o jogo oficial que o usuário possui**.

1.3. O HLMP **não é** o jogo nem o cliente do jogo:

- não contém, não inclui e não distribui o Hogwarts Legacy, os seus executáveis, arquivos `.pak`, modelos,
  texturas, áudio, textos ou qualquer outro arquivo ou conteúdo do jogo;
- não substitui nem dispensa a compra do jogo;
- **só funciona junto de uma cópia oficial e legítima do jogo**, comprada pelo usuário e instalada no computador
  dele, aberta pela loja em que foi adquirida.

## 2. Gratuito e de código aberto

2.1. O HLMP é **totalmente gratuito** e de **código aberto**, sob a Licença MIT ou a Licença Apache 2.0, à escolha
de quem usa.

2.2. Respeitando a licença escolhida, qualquer pessoa pode:

- baixar, usar, estudar e compilar o código;
- fazer **fork**, modificar e redistribuir, com ou sem alterações;
- **construir em cima** do projeto: servidores privados ou públicos, mods de servidor, conteúdo próprio,
  ferramentas e projetos derivados.

2.3. **Propósito.** O HLMP existe para apoiar a comunidade. A ideia é dar ferramentas para que cada pessoa
possa hospedar e desenvolver os seus próprios servidores, privados ou públicos, e jogar com os amigos,
transformando o Hogwarts Legacy num jogo multiplayer profundo, com bastante customização e personalização
estrutural. Dentro do projeto, cada um tem liberdade para desenvolver qualquer ideia para jogar com os amigos,
dentro da lei e destes termos.

2.4. Os mantenedores não vendem o HLMP, não cobram por ele e não oferecem versões pagas. Quem redistribuir ou
modificar o projeto responde pelo que fizer, conforme a licença escolhida e a lei.

2.5. **Componentes de terceiros.** O HLMP usa bibliotecas de código aberto de terceiros, cada uma com a sua
própria licença. O pacote do servidor para Windows e Linux pode incluir o MySQL Community Server, distribuído sob
a licença dele (GPLv2), que acompanha o pacote na pasta `mysql`. Essas licenças continuam valendo para esses
componentes.

## 3. Sem afiliação

3.1. O HLMP é um projeto independente, feito por fãs. **Não é afiliado, endossado, patrocinado nem aprovado**
pela Warner Bros. Games, pela Avalanche Software, pela Wizarding World, por J.K. Rowling, pela Epic Games, pela
Valve (Steam), pela Epic Games Store nem por qualquer outra loja ou plataforma.

3.2. Hogwarts Legacy, Wizarding World, Harry Potter, Unreal Engine, Steam, Epic Games Store e demais nomes e
marcas citados pertencem aos seus respectivos titulares. Eles aparecem aqui **apenas para identificar** o jogo
e as plataformas com que o HLMP interage (uso nominativo). Essa citação não indica parceria nem autorização.

## 4. Requisitos do usuário

4.1. Para usar o mod do cliente, você precisa ter uma **cópia legítima** do Hogwarts Legacy, comprada numa loja
oficial e instalada no seu computador.

4.2. Cumprir o contrato de licença do usuário final (EULA) e os termos de serviço do jogo e da loja é
**responsabilidade sua**. O HLMP não aceita esses termos em seu nome, não os altera e não garante que um uso
específico seja permitido por eles. Na dúvida, leia os termos do jogo e da loja antes de usar qualquer mod.

4.3. Você também é responsável por cumprir as leis do lugar onde vive e por respeitar as regras do servidor em
que entrar.

## 5. O que o HLMP não faz e para que é proibido usá-lo

5.1. O HLMP **não** faz, e é proibido usá-lo, modificá-lo ou distribuí-lo para:

- **contornar DRM**, verificação de licença ou qualquer outra proteção técnica do jogo ou das lojas;
- **pirataria**: distribuir o jogo, os seus arquivos ou assets, ou liberar conteúdo pago (DLCs, edições
  especiais, itens de loja) para quem não o comprou;
- **afetar os serviços online do jogo ou as lojas**, nem interferir neles;
- **trapacear contra terceiros** em serviços, modos ou recursos oficiais do jogo;
- **coletar dados de jogadores sem consentimento**, ou usar os dados de um servidor para algo além de fazê-lo
  funcionar.

5.2. **Sem telemetria.** O HLMP não tem telemetria nem envia dados para os mantenedores. Nenhum dado do jogador
sai da máquina dele, exceto para o servidor que **ele próprio** escolheu no launcher. As métricas do painel ficam
só na máquina do dono do servidor. Para descobrir o próprio IP público, o servidor pode fazer uma consulta STUN
vazia a servidores públicos (Cloudflare e Google), que veem apenas o endereço de origem. Nada sobre o servidor
ou os jogadores é enviado, e o dono pode desligar a consulta em `server.toml` (`discover_public_ip = false`).

5.3. O HLMP não modifica os arquivos do jogo instalados no disco. O mod é carregado na memória do processo do
jogo enquanto ele roda e, por padrão, bloqueia o save local durante a sessão multiplayer, para não misturar o
progresso do servidor com o do modo história.

## 6. Servidores de terceiros

6.1. Qualquer pessoa pode hospedar um servidor HLMP. **Quem hospeda é o único responsável por ele**, inclusive:

- as regras, a moderação e o comportamento exigido dos jogadores;
- o conteúdo, os mods de servidor e as configurações que instalar ou criar;
- os **dados dos jogadores** que o servidor guarda (contas, personagens, progresso, mensagens de chat e
  endereços IP, estes cifrados), a segurança desses dados e as cópias de segurança;
- o cumprimento das leis aplicáveis, como a **Lei Geral de Proteção de Dados (LGPD, Lei nº 13.709/2018)** e,
  conforme o público, outras leis de proteção de dados e de proteção a menores.

6.2. Os mantenedores do HLMP **não operam servidores de terceiros**, não têm acesso aos dados deles e não
respondem por eles, pelo que acontece neles nem pelas decisões dos seus donos.

6.3. Ao entrar num servidor, o jogador confia nele os dados da conta e do personagem. Entre só em servidores que
conhece e em que confia, e não repita em servidores HLMP a senha que usa em outros lugares.

## 7. Riscos

7.1. O HLMP é um **mod não oficial**. O mod do cliente é injetado no processo do jogo e interage com a memória
dele. Isso pode causar, entre outros problemas:

- travamentos, fechamento inesperado ou mau funcionamento do jogo;
- perda de progresso ou de saves;
- incompatibilidade depois de **atualizações do jogo**, que podem impedir o mod de funcionar até ser ajustado.

7.2. Faça **cópia de segurança dos seus saves** antes de usar o mod (no Windows, em geral na pasta
`%LOCALAPPDATA%\Phoenix\Saved`). Donos de servidor devem fazer cópia de segurança da pasta `data` do servidor.

7.3. **Use por sua conta e risco.**

## 8. Isenção de garantias e limitação de responsabilidade

8.1. O HLMP é fornecido **"no estado em que se encontra"** ("as is"), **sem garantias de qualquer tipo**,
expressas ou implícitas, inclusive de comercialização, adequação a um fim específico, funcionamento
ininterrupto ou sem erros, compatibilidade com versões do jogo e não violação de direitos.

8.2. Na máxima extensão permitida pela lei, os mantenedores e os contribuidores **não respondem por danos** de
qualquer natureza, diretos ou indiretos, decorrentes do uso ou da impossibilidade de uso do HLMP, inclusive
perda de dados ou de progresso, falhas do computador, suspensão de contas em serviços de terceiros, ou atos de
donos de servidores e de outros jogadores.

8.3. Esta seção resume, sem substituir, as cláusulas de isenção e limitação das licenças: a Licença MIT e as
seções 7 e 8 da Licença Apache 2.0. Nada aqui afasta direitos que a lei garanta de forma irrenunciável.

## 9. Contribuições

9.1. Salvo declaração expressa em contrário, toda contribuição enviada intencionalmente para inclusão no HLMP é
licenciada sob as **mesmas duas licenças** (MIT ou Apache 2.0, à escolha de quem usa), sem termos ou condições
adicionais, como é costume nos projetos Rust com licença dupla. Na Licença Apache 2.0, isso corresponde à
seção 5.

9.2. Ao contribuir, você declara que tem o direito de licenciar o que enviou nesses termos e que a contribuição
não contém arquivos ou conteúdo do jogo, nem código, textos ou recursos de terceiros cuja licença não o permita.

## 10. Conteúdo e artes

10.1. As artes do repositório (interfaces e ícones em `assets/`) são **próprias**, geradas especialmente para o
projeto. Elas não usam nomes, brasões, logotipos nem outros elementos oficiais da franquia.

10.2. Em projetos e materiais derivados (forks, servidores, divulgação), **não use nomes, brasões ou logotipos
oficiais** da franquia ou do jogo de modo que sugira que o seu projeto é oficial ou autorizado. Citar o nome do
jogo apenas para dizer com o que o projeto funciona continua permitido (seção 3.2).

10.3. Conteúdo, configurações e mods de servidor criados por donos de servidores pertencem aos seus autores, que
respondem por eles e pelas licenças do que usarem.

## 11. Alterações destes termos

11.1. Estes termos podem mudar. Cada versão traz número e data no topo e fica registrada no histórico do
repositório. A versão que vale para uma cópia do HLMP é a que acompanha essa cópia ou, para o código mais
recente, a que está publicada no repositório.

11.2. Se uma cláusula destes termos for considerada inválida, as demais continuam valendo.

**Versão atual:** 1.0, de 17/12/2026.

## 12. Contato

O contato com os mantenedores é feito **pelo repositório público do projeto**. Não há e-mail de contato. Não
envie dados pessoais, senhas ou dados de jogadores ao entrar em contato.

---

## Summary in English

- **What it is:** HLMP is a free, open-source mod and toolset (dedicated server, server panel, launcher and client
  mod) that creates and manages multiplayer servers on top of Hogwarts Legacy. It is **not** the game or the game
  client, does not include or distribute any game files, and only works with a legitimate copy of the game that
  the user bought and installed.
- **License:** MIT or Apache-2.0, at your option. You may download, use, study, fork, modify, redistribute and
  build on it, including private or public servers and derivative projects. Contributions are dual-licensed under
  the same terms, with no additional conditions.
- **No affiliation:** not affiliated with, endorsed or sponsored by Warner Bros. Games, Avalanche Software,
  Wizarding World, J.K. Rowling, Epic Games, Valve or any store. Trademarks belong to their owners and are used
  only to identify the game (nominative use).
- **Your responsibility:** comply with the game's and the store's EULA and terms. HLMP must not be used to bypass
  DRM, pirate content, affect official online services or stores, cheat against others in official services, or
  collect player data without consent. No telemetry: data only goes to the server the player chose.
- **Third-party servers:** whoever hosts a server is solely responsible for it, including player data and laws
  such as Brazil's LGPD. The maintainers do not operate third-party servers.
- **Risk and warranty:** unofficial mod injected into the game process; it may crash the game, lose progress or
  break after game updates. Back up your saves. Provided "as is", without warranty; use at your own risk.
- **Contact:** through the project's public repository only. Version 1.0, 17 Dec 2026. The Portuguese text
  prevails.
