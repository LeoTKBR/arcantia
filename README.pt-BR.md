<a name="top"></a>
<div align="center">

  <a href="#top">
    <img src="assets/readme/banner.png" alt="Arcantia — Hogwarts Legacy multiplayer" width="100%">
  </a>

  <h1>Arcantia</h1>

  <p><strong>Projeto multiplayer de código aberto para Hogwarts Legacy, com servidor dedicado, launcher e mod desenvolvidos em Rust.</strong></p>

  <p>
    <a href="README.md">English</a> ·
    <a href="README.pt-BR.md"><strong>Português (Brasil)</strong></a>
  </p>

  <p>
    <img src="https://img.shields.io/badge/Rust-1.90%2B-DE804D?style=flat-square&amp;logo=rust&amp;logoColor=white" alt="Rust 1.90+">
    <img src="https://img.shields.io/badge/Vers%C3%A3o-0.1.0-7865B5?style=flat-square" alt="Versão do workspace 0.1.0">
    <img src="https://img.shields.io/badge/Servidor-Windows%20%7C%20Linux-356B91?style=flat-square" alt="Servidor: Windows e Linux">
    <img src="https://img.shields.io/badge/Cliente-Windows-356B91?style=flat-square" alt="Cliente: Windows">
    <a href="LICENSE-MIT"><img src="https://img.shields.io/badge/Licen%C3%A7a-MIT%20%2F%20Apache%202.0-B59B5C?style=flat-square" alt="Licença dupla MIT ou Apache 2.0"></a>
  </p>

  <p>
    <a href="https://leotkbr.github.io/arcantia/pt-br/"><strong>Site oficial</strong></a> ·
    <a href="https://leotkbr.github.io/arcantia/pt-br/downloads/">Downloads</a> ·
    <a href="#recursos">Recursos</a> ·
    <a href="#estado-do-projeto">Estado</a> ·
    <a href="#primeiros-passos">Primeiros passos</a> ·
    <a href="#arquitetura">Arquitetura</a> ·
    <a href="#documentação">Docs</a> ·
    <a href="#faq">FAQ</a>
  </p>

</div>

> [!NOTE]
> O Arcantia é um projeto independente de fãs, não oficial e sem afiliação com Warner Bros. Games, Avalanche Software ou Wizarding World. Requer sua própria cópia instalada de Hogwarts Legacy; não fornece nem distribui o jogo.

## Visão geral

O Arcantia é um projeto de código aberto criado para transformar uma experiência de jogo individual em um **mundo multiplayer compartilhado**. Um servidor dedicado controla regras de jogo, contas, progressão dos personagens e estado do mundo, enquanto o launcher e o mod conectam o jogo instalado de cada jogador a esse mundo.

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="assets/readme/launcher.png" alt="Arte original do launcher: um castelo sob a lua crescente" width="100%">
      <h3>Experiência do jogador</h3>
      Crie sua conta e personagem, entre em um servidor da comunidade, explore ao lado de outros jogadores e progrida em um mundo compartilhado.
    </td>
    <td width="50%" valign="top">
      <img src="assets/readme/server.png" alt="Arte original do servidor: uma torre sob a lua luminosa" width="100%">
      <h3>Controle do servidor</h3>
      Hospede seu próprio mundo, personalize regras e conteúdos, gerencie jogadores e estenda o comportamento do servidor com JavaScript.
    </td>
  </tr>
</table>

## Recursos

| Sistema | Funcionalidades |
| :--- | :--- |
| 🌐 **Mundo compartilhado** | Replicação de jogadores e entidades, interpolação, área de interesse, reconexão e sincronização de hora e clima. |
| ⚔️ **Combate e PvP** | Vida, dano, feitiços e reaparecimento autoritativos no servidor, com três modos de PvP configuráveis. |
| ✨ **Personagens e progressão** | Contas, visual, seleção de casa, XP, níveis, rates configuráveis e persistência dos dados. |
| 🗺️ **Conteúdo do mundo** | Criaturas e NPCs controlados pelo servidor, lojas, ouro, saque, inventário e conteúdo personalizado em TOML. |
| 🧩 **Extensibilidade** | Mods de servidor em JavaScript, API com permissões, armazenamento e limites de execução. |
| 🛡️ **Administração** | Painel, busca de jogadores, expulsão/banimento, avisos, convites de uso único, histórico de chat, métricas e configurações. |
| 🔐 **Rede e persistência** | QUIC, fixação de certificado TLS, troca de chaves pós-quântica, MySQL gerenciado, migrações e saves configuráveis. |

## Estado do projeto

**Em desenvolvimento inicial · versão 0.1.0 do workspace.** O estado abaixo segue o [roadmap](docs/roadmap.md) e as [notas de verificação do runtime](docs/mod-runtime.md) do repositório.

| Componente | Situação |
| :--- | :--- |
| Servidor dedicado (Windows / Linux) | Implementado; contas, mundo autoritativo, combate, conteúdo, persistência e mods. |
| Painel de hospedagem (Windows) | Implementado; gestão local do servidor, administração de jogadores, métricas e configurações. |
| Launcher (Windows) | Implementado; contas, criação de personagem, detecção Steam/Epic e abertura do jogo com o mod. |
| Rede e sincronização do mod | Testes ponta a ponta sem o jogo, com uma ponte de jogo simulada. |
| Integração com o jogo | Verificação relatada no conteúdo **1613387** para entrada no mundo, visual, jogadores remotos, criaturas, HUD e hora/clima, entre outros comportamentos essenciais. |

> [!IMPORTANT]
> Ainda faltam verificações no jogo da interface de inventário/loja, efeitos de feitiços, duelos reais entre duas pessoas, viagem rápida e calibração de movimento. A capacidade padrão está configurada para **1.000 jogadores**, mas o teste de carga com 1.000 jogadores continua pendente. Isso não é uma garantia de concorrência medida. A compatibilidade com outras versões do jogo pode exigir atualizações.

A identidade pública do projeto agora é **Arcantia**. Os identificadores técnicos existentes (como `arcantia-server`, `arcantia-launcher` e `arcantia_mod.dll`) foram mantidos nesta documentação para que os comandos e nomes dos executáveis continuem correspondendo ao código atual. Os arquivos de distribuição publicados utilizam a identidade Arcantia.

Consulte o [roadmap completo](docs/roadmap.md) para acompanhar as próximas etapas.

## Primeiros passos

Escolha o pacote conforme seu objetivo no [GitHub Releases](https://github.com/LeoTKBR/arcantia/releases). A versão inicial (0.1.0) disponibiliza pacotes ZIP para o launcher e o servidor Windows. Para gerar o servidor Linux ou compilar a partir do código-fonte, siga as instruções abaixo.

### Jogar em um servidor · Windows

1. Extraia o pacote ZIP do launcher Windows (`arcantia-launcher-<versão>-windows.zip` nas versões publicadas) em uma pasta própria. Mantenha `arcantia-launcher.exe` e `arcantia_mod.dll` juntos.
2. Abra `arcantia-launcher.exe` e adicione o endereço fornecido pelo dono do servidor.
3. Cadastre-se ou entre na sua conta, escolha a casa e o corpo e clique em **JOGAR**.
4. Na primeira sessão, defina o visual no criador de personagem do jogo. Ele ficará salvo no servidor.

É necessária uma cópia legítima de Hogwarts Legacy instalada localmente.

### Hospedar um servidor

| Plataforma | Pacote | Inicialização |
| :--- | :--- | :--- |
| Windows x64 | `arcantia-server-<versão>-windows.zip` (release) | `arcantia-host.exe` (painel) ou `arcantia-server.exe` (console) |
| Linux x86_64 | `arcantia-server-<versão>-linux-x86_64.tar.gz` | `iniciar-servidor.sh` / servidor console |

1. Extraia o pacote do servidor em uma pasta própria. No Windows, abra `arcantia-host.exe` e selecione **Iniciar servidor**. No Linux, siga as [instruções do pacote](packaging/server-linux/LEIA-ME.txt).
2. O banco gerenciado, o certificado e a chave de dados são inicializados em `data/`. Configure o servidor por `server.toml` ou pelo painel no Windows.
3. Configure o acesso pela rede. A porta padrão é **7777 TCP e UDP**. O servidor tenta abrir a porta no roteador (UPnP, NAT-PMP e PCP); siga a orientação do painel caso seja preciso configurar manualmente ou lidar com CGNAT. O pacote Windows inclui `liberar-firewall.bat`.
4. Compartilhe o endereço do servidor com os jogadores. Mantenha chaves e credenciais privadas e faça backups regulares de `data/`, `server.toml` e conteúdo personalizado em `content/`.

<table>
  <tr><th align="left">Configure seu mundo</th><th align="left">Personalize seu mundo</th></tr>
  <tr>
    <td valign="top">
      <a href="config/server.example.toml">Modelo de configuração do servidor</a><br>
      <a href="docs/painel.md">Guia do painel</a><br>
      <code>no_pvp</code> · <code>pvp</code> · <code>pvp_enforced</code>
    </td>
    <td valign="top">
      <a href="config/content/README.md">Conteúdo personalizado (TOML)</a><br>
      <a href="docs/mods.md">Mods de servidor em JavaScript</a><br>
      <a href="docs/map.md">Mapa do servidor e editor de mapa</a><br>
      Criaturas, NPCs, itens, feitiços, spawns, portas, baús, teleportes, viagem rápida e zonas
    </td>
  </tr>
</table>

### Crie o conteúdo do seu servidor

Tudo o que você consegue criar para o seu servidor na versão atual está no **[INSTRUCTIONS.md](INSTRUCTIONS.md)**:
configuração, criaturas, NPCs, lojas, itens e feitiços próprios, o mapa do servidor e o editor do painel, mods do
servidor em JavaScript (inclusive mods que usam outros mods), o que o servidor consegue mudar no jogo e como estender
o código num fork.

## Compilar a partir do código-fonte

### Pré-requisitos

- Rust stable, com versão mínima 1.90 (veja a [toolchain](rust-toolchain.toml)).
- Windows 10/11 x64, MSVC e Visual Studio Build Tools com Desenvolvimento para desktop com C++ para launcher, mod e painel.
- Para o servidor console Linux: Linux x86_64, compilador C, `curl` ou `wget` e `xz`. O MySQL gerenciado também precisa de `libaio` e `libnuma`; não execute como root.
- Jogo instalado localmente apenas para testes dentro do jogo.

### Pacotes de distribuição

**Windows** (Prompt de Comando, na raiz do repositório):

```bat
build.bat --check
```

**Linux** (na raiz do repositório):

```sh
sh ./build.sh --check
```

Os artefatos são gerados em `builds/`. No Windows, os pacotes de launcher/mod e servidor são separados; no Linux é gerado um tarball do servidor console. Os scripts preparam o MySQL gerenciado e executam as verificações e os testes pertinentes. Veja o [guia de desenvolvimento](docs/development.md) para opções e pré-requisitos.

### Desenvolvimento local

```bash
# Executar os testes
cargo test --workspace

# Iniciar o servidor console (ou use arcantia-host no Windows)
cargo run -p arcantia-server -- --config config/server.example.toml

# Simular jogadores em outro terminal
cargo run -p arcantia-bot -- --address 127.0.0.1:7777 --fingerprint <hex> --count 3
```

Para o cliente Windows, execute `cargo build-client` e abra `builds/target/release/arcantia-launcher.exe`. A DLL deve permanecer junto ao launcher.

Para usar o MySQL gerenciado localmente, prepare o runtime com `build.bat --mysql-only` no Windows ou `sh ./build.sh --mysql-only` no Linux. Como alternativa, configure uma instância externa de MySQL.

## Arquitetura

O servidor é a fonte de verdade. O launcher autentica os jogadores, o mod sincroniza o jogo local e o servidor valida as ações e persiste o estado autoritativo.

```mermaid
flowchart LR
    subgraph PC["Jogador · Windows"]
        L["arcantia-launcher"]
        M["arcantia-mod<br/>Integração com o jogo"]
        L -->|"Abertura + ticket de sessão"| M
    end
    subgraph HOST["Hospedagem · Windows / Linux"]
        H["arcantia-host<br/>Painel Windows"]
        S["arcantia-server<br/>Mundo autoritativo"]
        DB[("MySQL")]
        C["Conteúdo TOML"]
        J["Mods JavaScript"]
        H --> S
        S --> DB
        C --> S
        S <--> J
    end
    L -->|"TCP / TLS · 7777"| S
    M <-->|"QUIC / UDP · 7777"| S
```

<details>
<summary><strong>Estrutura do repositório</strong></summary>

| Caminho | Responsabilidade |
| :--- | :--- |
| [crates/arcantia-protocol](crates/arcantia-protocol/) | Mensagens, serialização, validação e regras compartilhadas. |
| [crates/arcantia-net](crates/arcantia-net/) | QUIC, TLS e portal de contas. |
| [crates/arcantia-server](crates/arcantia-server/) | Mundo autoritativo, persistência, conteúdo, mapa do servidor, mods e segurança. |
| [crates/arcantia-host](crates/arcantia-host/) | Painel gráfico do servidor, com o editor de mapa. |
| [crates/arcantia-launcher](crates/arcantia-launcher/) | Launcher do jogador e transferência da sessão. |
| [crates/arcantia-mod](crates/arcantia-mod/) | Integração com o jogo e sincronização. |
| [crates/arcantia-sdk](crates/arcantia-sdk/) | Layouts da Unreal Engine e tipos gerados. |
| [crates/arcantia-ui](crates/arcantia-ui/) | Interface, artes e widgets compartilhados. |
| [tools/](tools/) | Gerador de SDK, jogadores simulados, scripts de teste no jogo (`dev-game`) e geração de artes. |
| [sdk/](sdk/) | Headers do jogo e bindings. |
| [config/](config/) | Configuração do servidor, conteúdo e exemplos de mapa e de mods. |
| [packaging/](packaging/) | Modelos e scripts de distribuição. |
| [assets/](assets/) | Artes e ícones do projeto. |
| [docs/](docs/) | Documentação técnica e decisões de arquitetura. |

</details>

## Documentação

| Tema | Referência |
| :--- | :--- |
| Arquitetura e protocolo de rede | [Arquitetura](docs/architecture.md) · [Protocolo](docs/protocol.md) · [Desempenho](docs/desempenho.md) |
| Integração com a engine e SDK | [Runtime do mod](docs/mod-runtime.md) · [SDK](docs/sdk.md) |
| Desenvolvimento e planejamento | [Desenvolvimento](docs/development.md) · [Roadmap](docs/roadmap.md) |
| Hospedagem e extensões | [Painel do servidor](docs/painel.md) · [Mods do servidor](docs/mods.md) · [Mapa do servidor](docs/map.md) |
| Criar conteúdo para o seu servidor | [INSTRUCTIONS.md](INSTRUCTIONS.md) |
| Dados e decisões de design | [Migrações do banco](crates/arcantia-server/migrations/README.md) · [ADRs](docs/adr/) |
| Convenções do repositório e agentes de IA | [CLAUDE.md](CLAUDE.md) · [Guia para agentes de IA](docs/ia.md) |

## FAQ

### Hogwarts Legacy tem um mod multiplayer?

Sim. O Arcantia é um mod multiplayer independente e não oficial para Hogwarts Legacy. Ele conecta as cópias instaladas do jogo a um mundo compartilhado, hospedado em um servidor dedicado. Não se trata de um modo multiplayer oficial dos desenvolvedores do jogo.

### O que é o Arcantia?

O Arcantia é um projeto multiplayer de código aberto desenvolvido em Rust, composto por um launcher, um mod de integração com o jogo e um servidor dedicado. O servidor gerencia contas, personagens, progressão, regras de jogo e o estado autoritativo do mundo compartilhado.

### Como jogar Hogwarts Legacy com amigos?

Baixe o pacote Windows do Arcantia Launcher no [GitHub Releases](https://github.com/LeoTKBR/arcantia/releases), extraia os arquivos e adicione o endereço de um servidor Arcantia compatível. Cada amigo precisa ter sua própria cópia legítima de Hogwarts Legacy instalada localmente e entrar no mesmo servidor com uma versão compatível do launcher e do mod. Consulte os [primeiros passos](#primeiros-passos).

### Como hospedar um servidor multiplayer de Hogwarts Legacy?

Baixe o pacote Windows do Arcantia Server no [GitHub Releases](https://github.com/LeoTKBR/arcantia/releases) ou compile o servidor a partir do código-fonte no Windows ou Linux. Extraia o pacote, inicie o servidor e configure-o pelo arquivo `server.toml` ou pelo painel de hospedagem no Windows. Para permitir conexões externas, disponibilize a porta configurada na rede. A porta padrão é `7777`, via TCP e UDP. Consulte [Hospedar um servidor](#hospedar-um-servidor).

### O Arcantia é gratuito e de código aberto?

Sim. O código-fonte do Arcantia está disponível gratuitamente sob a [Licença MIT](LICENSE-MIT) ou a [Licença Apache 2.0](LICENSE-APACHE), à sua escolha. Hogwarts Legacy não está incluído; os jogadores precisam adquirir uma cópia legítima do jogo separadamente.

### O Arcantia oferece suporte a servidores dedicados?

Sim. O Arcantia disponibiliza um servidor dedicado que funciona de forma independente do launcher dos jogadores. É possível compilá-lo para Windows e Linux. Os administradores controlam seu próprio mundo, configurações, dados e gestão de jogadores; no Windows, o painel de hospedagem fornece uma interface gráfica para gerenciar o servidor local.

### Posso criar servidores multiplayer personalizados para Hogwarts Legacy?

Sim. O Arcantia permite personalizar regras, rates de progressão, modos de PvP e conteúdo do mundo. Os administradores podem definir conteúdo em TOML e ampliar o comportamento do servidor com mods JavaScript por meio de uma API com permissões. Consulte a [configuração do servidor](config/server.example.toml), o [guia de conteúdo](INSTRUCTIONS.md) e a [documentação de mods](docs/mods.md).

### Onde baixar o Arcantia Launcher e o Arcantia Server?

A distribuição oficial do projeto está disponível na [página de releases do Arcantia no GitHub](https://github.com/LeoTKBR/arcantia/releases). A versão 0.1.0 inclui pacotes ZIP separados para o launcher e o servidor Windows. Os pacotes do servidor Linux podem ser gerados a partir do código-fonte conforme as instruções de compilação.

### Quais plataformas o Arcantia suporta?

O launcher e o mod de integração com o jogo são destinados ao Windows x64. O servidor dedicado pode ser compilado para Windows x64 e Linux x86_64. O painel gráfico de hospedagem está disponível para Windows; no Linux, a hospedagem utiliza o servidor de console.

### O Arcantia inclui Hogwarts Legacy?

Não. O Arcantia é um projeto independente de fãs. Ele não fornece nem distribui Hogwarts Legacy, e os jogadores precisam ter sua própria cópia legítima do jogo instalada.

### Quantos jogadores um servidor Arcantia suporta?

A configuração padrão permite até 1.000 jogadores, mas o teste de carga com 1.000 jogadores continua pendente. A capacidade real depende dos recursos do servidor, das condições de rede, da atividade do mundo e da carga de trabalho. O limite configurado não representa uma garantia de concorrência validada.

### O Arcantia é compatível com todas as versões de Hogwarts Legacy?

A compatibilidade com todas as versões do jogo não é garantida. O repositório registra verificações dentro do jogo para o conteúdo 1613387, com outras validações de gameplay ainda pendentes. O Arcantia está em desenvolvimento inicial; consulte o [estado do projeto](#estado-do-projeto), o [roadmap](docs/roadmap.md) e as notas de versão para acompanhar a compatibilidade e as limitações atuais.

## Contribuindo

O Arcantia é gratuito e de código aberto. Você pode estudar o código, fazer fork, modificar e construir sobre o projeto conforme suas licenças. Antes de alterar o workspace, consulte o [guia de desenvolvimento](docs/development.md), o [roadmap](docs/roadmap.md) e as convenções em [CLAUDE.md](CLAUDE.md). As contribuições entram sob as duas licenças, MIT e Apache 2.0.

## Licença e aviso legal

O projeto possui licença dupla, à sua escolha: [Licença MIT](LICENSE-MIT) ou [Licença Apache 2.0](LICENSE-APACHE).

O Arcantia não é Hogwarts Legacy nem distribui o jogo. Nomes e marcas de terceiros pertencem aos respectivos titulares. Consulte os [Termos de Uso](TERMOS-DE-USO.md) e o [Aviso Legal](AVISO-LEGAL.md) do projeto. Versões em inglês: [Terms of Use](TERMS-OF-USE.md) · [Legal Notice](LEGAL-NOTICE.md).

---

<div align="center">
  <img src="assets/readme/arcantia-mark.png" width="58" alt="Ícone do projeto Arcantia">
  <p><strong>Arcantia</strong> · Um projeto multiplayer independente</p>
  <a href="#top">Voltar ao topo</a> · <a href="README.md">English</a>
</div>


### Saídas de compilação centralizadas

Todos os arquivos gerados ficam em `builds/`: `target/` guarda o cache incremental
compartilhado do Cargo, `cache/` guarda os runtimes baixados, e `launcher/`, `server/`
e `server-linux/` contêm as distribuições executáveis. Ferramentas e símbolos ficam
somente em `builds/target/release`. `cargo clean` remove `builds/target` e preserva os dados em `builds/server`.
Ao executar pelo Cargo, passe `--config builds/server/server.toml` para manter os dados fora do cache.
Os diretórios `build` dentro de `target` pertencem ao Cargo e são necessários.

A compilação normal não cria arquivos compactados. Use `build.bat --zip` ou
`sh ./build.sh --tar` para distribuir. `--out` altera somente o destino dos pacotes;
`CARGO_TARGET_DIR` e `--mysql-cache` permitem destinos externos explícitos.
Os modelos de configuração são referências de fábrica; as configurações ativas
são preservadas e podem divergir deles. As cópias executáveis nos pacotes permitem
rodar o servidor sem depender do cache e sem alterar seus dados ao recompilar.

Os executáveis, crates, DLL e variáveis de ambiente usam `arcantia`/`ARCANTIA`.
Protocolo, contextos de dados, API de scripts e pastas dos aplicativos usam exclusivamente Arcantia.

No Windows, o build compila launcher, mod, painel e servidor por padrão.
Use `--tools` para compilar também `arcantia-bot` e `arcantia-sdk-gen`.

`cargo build` também omite as ferramentas por padrão; use `cargo build -p arcantia-bot -p arcantia-sdk-gen` ou `--workspace` quando necessário.
