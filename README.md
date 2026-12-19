<a name="top"></a>
<div align="center">

  <a href="#top">
    <img src="assets/readme/banner.png" alt="Arcantia — Hogwarts Legacy multiplayer" width="100%">
  </a>

  <h1>Arcantia</h1>

  <p><strong>An open-source multiplayer project for Hogwarts Legacy, featuring a dedicated server, launcher and game mod written in Rust.</strong></p>

  <p>
    <a href="README.md"><strong>English</strong></a> ·
    <a href="README.pt-BR.md">Português (Brasil)</a>
  </p>

  <p>
    <img src="https://img.shields.io/badge/Rust-1.90%2B-DE804D?style=flat-square&amp;logo=rust&amp;logoColor=white" alt="Rust 1.90+">
    <img src="https://img.shields.io/badge/Version-0.1.0-7865B5?style=flat-square" alt="Workspace version 0.1.0">
    <img src="https://img.shields.io/badge/Server-Windows%20%7C%20Linux-356B91?style=flat-square" alt="Server: Windows and Linux">
    <img src="https://img.shields.io/badge/Client-Windows-356B91?style=flat-square" alt="Client: Windows">
    <a href="LICENSE-MIT"><img src="https://img.shields.io/badge/License-MIT%20%2F%20Apache%202.0-B59B5C?style=flat-square" alt="Dual MIT or Apache 2.0 license"></a>
  </p>

  <p>
    <a href="https://leotkbr.github.io/arcantia/"><strong>Official website</strong></a> ·
    <a href="https://leotkbr.github.io/arcantia/downloads/">Downloads</a> ·
    <a href="#features">Features</a> ·
    <a href="#project-status">Status</a> ·
    <a href="#getting-started">Get started</a> ·
    <a href="#architecture">Architecture</a> ·
    <a href="#documentation">Docs</a> ·
    <a href="#faq">FAQ</a>
  </p>

</div>

> [!NOTE]
> Arcantia is an independent, unofficial fan project. It is not affiliated with Warner Bros. Games, Avalanche Software or Wizarding World. It requires your own installed copy of Hogwarts Legacy; it does not provide or distribute the game.

## Overview

Arcantia is an open-source project designed to turn an individually hosted game experience into a **shared multiplayer world**. A dedicated server controls gameplay rules, player accounts, character progression and world state, while the launcher and mod connect each player's installed game to that world.

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="assets/readme/launcher.png" alt="Original launcher artwork: a castle beneath a crescent moon" width="100%">
      <h3>Player experience</h3>
      Create an account and character, join a community server, explore alongside other players and progress through a shared world.
    </td>
    <td width="50%" valign="top">
      <img src="assets/readme/server.png" alt="Original server artwork: a tower beneath a glowing moon" width="100%">
      <h3>Server ownership</h3>
      Host your own world, customize its rules and content, manage players and extend server behavior with JavaScript.
    </td>
  </tr>
</table>

## Features

| System | Capabilities |
| :--- | :--- |
| 🌐 **Shared world** | Player and entity replication, interpolation, area of interest, reconnect support and synchronized time and weather. |
| ⚔️ **Combat & PvP** | Server-authoritative health, damage, spells, respawning and three configurable PvP modes. |
| ✨ **Characters & progression** | Accounts, character appearance, house selection, XP, levels, configurable rates and persistent data. |
| 🗺️ **World content** | Server-controlled creatures and NPCs, shops, gold, loot, inventory and custom TOML content. |
| 🧩 **Extensibility** | JavaScript server mods, a permission-based API, storage and runtime limits. |
| 🛡️ **Administration** | Host dashboard, player search, kick/ban, announcements, single-use invites, chat history, metrics and settings. |
| 🔐 **Networking & persistence** | QUIC, TLS certificate pinning, post-quantum key exchange, managed MySQL, migrations and configurable saves. |

## Project status

**Early development · workspace version 0.1.0.** The following status is based on the repository's [roadmap](docs/roadmap.md) and [runtime verification notes](docs/mod-runtime.md).

| Component | Status |
| :--- | :--- |
| Dedicated server (Windows / Linux) | Implemented; accounts, authoritative world, combat, content, persistence and server mods. |
| Host dashboard (Windows) | Implemented; local server management, player administration, metrics and configuration. |
| Launcher (Windows) | Implemented; accounts, character creation, Steam/Epic detection and game launch with mod. |
| Mod networking and synchronization | End-to-end tests without the game using a mock game bridge. |
| Game integration | Reported verified on game content build **1613387** for world entry, appearance, remote players, creatures, HUD and time/weather, among other core behavior. |

> [!IMPORTANT]
> The roadmap still calls for in-game checks of inventory/shop UI, spell effects, real two-player duels, fast travel and movement calibration. The default capacity is configured for **1,000 players**, but the 1,000-player load test remains pending. This is not a measured concurrency guarantee. Compatibility with other game builds may require updates.

The public project identity is now **Arcantia**. Existing technical identifiers (such as `arcantia-server`, `arcantia-launcher` and `arcantia_mod.dll`) remain unchanged in this documentation so that the commands and executable names match the current code. Release archive names use the Arcantia branding.

See the [full roadmap](docs/roadmap.md) for the remaining work. The existing technical documentation is primarily in Portuguese.

## Getting started

Choose the appropriate package for your role from [GitHub Releases](https://github.com/LeoTKBR/arcantia/releases). The initial release (0.1.0) provides Windows launcher and server ZIP packages. To build the Linux server or compile from source, follow the build instructions below.

### Play on a server · Windows

1. Extract the Windows launcher ZIP package (`arcantia-launcher-<version>-windows.zip` for published releases) into its own folder. Keep `arcantia-launcher.exe` and `arcantia_mod.dll` together.
2. Open `arcantia-launcher.exe` and add the server address provided by its owner.
3. Register or sign in, select your house and body type, then click **Play** (`JOGAR`).
4. On your first session, create your character in the game's character creator. Its appearance is saved by the server.

A legitimate, locally installed copy of Hogwarts Legacy is required.

### Host a server

| Platform | Package | Entry point |
| :--- | :--- | :--- |
| Windows x64 | `arcantia-server-<version>-windows.zip` (release) | `arcantia-host.exe` (dashboard) or `arcantia-server.exe` (console) |
| Linux x86_64 | `arcantia-server-<version>-linux-x86_64.tar.gz` | `iniciar-servidor.sh` / console server |

1. Extract the server package into a dedicated directory. On Windows, open `arcantia-host.exe` and select **Start server** (`Iniciar servidor`). On Linux, follow the [packaged instructions](packaging/server-linux/LEIA-ME.txt).
2. The managed database, certificate and data key are initialized in `data/`. Configure the server using `server.toml` or the Windows dashboard.
3. Configure network access. The default port is **7777 TCP and UDP**. The server attempts router port mapping (UPnP, NAT-PMP and PCP); follow the dashboard's guidance if manual configuration or CGNAT solutions are needed. The Windows package includes `liberar-firewall.bat`.
4. Share the server address with players. Keep private keys and credentials private and regularly back up `data/`, `server.toml` and custom `content/`.

<table>
  <tr><th align="left">Configure your world</th><th align="left">Customize your world</th></tr>
  <tr>
    <td valign="top">
      <a href="config/server.example.toml">Server configuration template</a><br>
      <a href="docs/painel.md">Host dashboard guide</a><br>
      <code>no_pvp</code> · <code>pvp</code> · <code>pvp_enforced</code>
    </td>
    <td valign="top">
      <a href="config/content/README.md">Custom content (TOML)</a><br>
      <a href="docs/mods.md">JavaScript server mods</a><br>
      <a href="docs/map.md">Server map and map editor</a><br>
      Creatures, NPCs, items, spells, spawns, doors, chests, teleports, fast travel and zones
    </td>
  </tr>
</table>

### Build your own server content

Everything you can create for your own server in the current version is in **[INSTRUCTIONS.md](INSTRUCTIONS.md)**
(Portuguese): server configuration, custom creatures, NPCs, shops, items and spells, the server map and its editor,
JavaScript server mods (including mods that build on other mods), what the server can change in the game, and how
to extend the code in a fork.

## Build from source

### Requirements

- Rust stable, with minimum Rust version 1.90 (see [toolchain](rust-toolchain.toml)).
- Windows 10/11 x64, MSVC and Visual Studio Build Tools with Desktop development with C++ for the launcher, mod and dashboard.
- For the Linux console server: Linux x86_64, C compiler, `curl` or `wget`, and `xz`. Managed MySQL also requires `libaio` and `libnuma`; do not run it as root.
- A locally installed game for in-game testing only.

### Distribution packages

**Windows** (Command Prompt, repository root):

```bat
build.bat --check
```

**Linux** (repository root):

```sh
sh ./build.sh --check
```

Artifacts are written to `builds/`. Windows packages include the launcher/mod and server separately; Linux produces a console-server tarball. The scripts prepare managed MySQL and validate the relevant build and tests. See [development setup](docs/development.md) for options and prerequisites.

### Local development

```bash
# Run tests
cargo test --workspace

# Start the console server (or use arcantia-host on Windows)
cargo run -p arcantia-server -- --config config/server.example.toml

# Simulate players in a separate terminal
cargo run -p arcantia-bot -- --address 127.0.0.1:7777 --fingerprint <hex> --count 3
```

For the Windows client, run `cargo build-client`, then open `builds/target/release/arcantia-launcher.exe`. The DLL must remain beside the launcher.

For local managed MySQL, prepare the runtime with `build.bat --mysql-only` on Windows or `sh ./build.sh --mysql-only` on Linux. Alternatively, configure an external MySQL instance.

## Architecture

The server is the source of truth. The launcher authenticates players, the mod synchronizes the local game, and the server validates gameplay actions and persists authoritative state.

```mermaid
flowchart LR
    subgraph PC["Player · Windows"]
        L["arcantia-launcher"]
        M["arcantia-mod<br/>Game integration"]
        L -->|"Launch + session ticket"| M
    end
    subgraph HOST["Server host · Windows / Linux"]
        H["arcantia-host<br/>Windows dashboard"]
        S["arcantia-server<br/>Authoritative world"]
        DB[("MySQL")]
        C["TOML content"]
        J["JavaScript mods"]
        H --> S
        S --> DB
        C --> S
        S <--> J
    end
    L -->|"TCP / TLS · 7777"| S
    M <-->|"QUIC / UDP · 7777"| S
```

<details>
<summary><strong>Repository layout</strong></summary>

| Path | Responsibility |
| :--- | :--- |
| [crates/arcantia-protocol](crates/arcantia-protocol/) | Messages, serialization, validation and shared rules. |
| [crates/arcantia-net](crates/arcantia-net/) | QUIC, TLS and account portal. |
| [crates/arcantia-server](crates/arcantia-server/) | Authoritative world, persistence, content, server map, mods and security. |
| [crates/arcantia-host](crates/arcantia-host/) | Graphical server panel, including the map editor. |
| [crates/arcantia-launcher](crates/arcantia-launcher/) | Player launcher and session handoff. |
| [crates/arcantia-mod](crates/arcantia-mod/) | Game integration and synchronization. |
| [crates/arcantia-sdk](crates/arcantia-sdk/) | Unreal Engine layouts and generated types. |
| [crates/arcantia-ui](crates/arcantia-ui/) | Shared UI, artwork and widgets. |
| [tools/](tools/) | SDK generator, simulated players, in-game test scripts (`dev-game`) and asset generation tools. |
| [sdk/](sdk/) | Game headers and bindings. |
| [config/](config/) | Server configuration, content, map and mod examples. |
| [packaging/](packaging/) | Distribution templates and scripts. |
| [assets/](assets/) | Project artwork and icons. |
| [docs/](docs/) | Technical documentation and architecture decisions. |

</details>

## Documentation

| Topic | Reference |
| :--- | :--- |
| Architecture and network protocol | [Architecture](docs/architecture.md) · [Protocol](docs/protocol.md) · [Performance](docs/desempenho.md) |
| Engine integration and SDK | [Mod runtime](docs/mod-runtime.md) · [SDK](docs/sdk.md) |
| Development and planning | [Development](docs/development.md) · [Roadmap](docs/roadmap.md) |
| Hosting and extensions | [Host dashboard](docs/painel.md) · [Server mods](docs/mods.md) · [Server map](docs/map.md) |
| Building your own server content | [INSTRUCTIONS.md](INSTRUCTIONS.md) (Portuguese) |
| Data and design decisions | [Database migrations](crates/arcantia-server/migrations/README.md) · [ADRs](docs/adr/) |
| Repository conventions and AI agents | [CLAUDE.md](CLAUDE.md) · [Guide for AI agents](docs/ia.md) |

## FAQ

### Does Hogwarts Legacy have a multiplayer mod?

Yes. Arcantia is an independent, unofficial multiplayer mod for Hogwarts Legacy. It connects players' installed copies of the game to a shared world hosted on a dedicated server. It is not an official multiplayer mode from the game's developers.

### What is Arcantia?

Arcantia is an open-source multiplayer project written in Rust, consisting of a player launcher, a game integration mod and a dedicated server. The server manages accounts, characters, progression, gameplay rules and the authoritative state of the shared world.

### How can I play Hogwarts Legacy with friends?

Download the Windows Arcantia Launcher package from [GitHub Releases](https://github.com/LeoTKBR/arcantia/releases), extract it, and add the address of a compatible Arcantia server. Each friend needs their own legitimate copy of Hogwarts Legacy installed locally and must join the same server using a compatible launcher and mod version. See [Getting started](#getting-started).

### How can I host a Hogwarts Legacy multiplayer server?

Download the Arcantia Server package for Windows from [GitHub Releases](https://github.com/LeoTKBR/arcantia/releases), or build the server from source on Windows or Linux. Extract the package, start the server and configure it through `server.toml` or the Windows host dashboard. For remote players, ensure that the configured network port is reachable. The default is `7777` over TCP and UDP. See [Host a server](#host-a-server).

### Is Arcantia free and open source?

Yes. Arcantia's source code is freely available under either the [MIT License](LICENSE-MIT) or [Apache License 2.0](LICENSE-APACHE). Hogwarts Legacy itself is not included; players must obtain their own legitimate copy of the game separately.

### Does Arcantia support dedicated servers?

Yes. Arcantia provides a dedicated server that runs independently of the player launcher. It supports Windows and Linux server builds. Hosts control their own world, settings, data and player administration; the Windows host dashboard provides a graphical interface for local server management.

### Can I create custom Hogwarts Legacy multiplayer servers?

Yes. Arcantia supports server-specific rules, progression rates, PvP modes and custom world content. Server owners can define content using TOML and extend server behavior with JavaScript mods using a permission-based API. See the [server configuration](config/server.example.toml), [content guide](INSTRUCTIONS.md) and [server mod documentation](docs/mods.md).

### Where can I download Arcantia Launcher and Arcantia Server?

The official project distribution is available on the [Arcantia GitHub Releases page](https://github.com/LeoTKBR/arcantia/releases). Release 0.1.0 includes separate Windows ZIP packages for the launcher and server. Linux server builds can be generated from source using the documented build instructions.

### Which platforms does Arcantia support?

The launcher and game integration mod target Windows x64. The dedicated server can be built for Windows x64 and Linux x86_64. The graphical host dashboard is available for Windows; Linux hosting uses the console server.

### Does Arcantia include Hogwarts Legacy?

No. Arcantia is a separate, independent fan project. It does not provide or distribute Hogwarts Legacy, and players need their own legitimate installed copy of the game.

### How many players can an Arcantia server support?

The default server configuration allows up to 1,000 players, but the 1,000-player load test is still pending. Actual capacity depends on server resources, network conditions, world activity and workload. The configured limit is not a verified concurrency guarantee.

### Is Arcantia compatible with every version of Hogwarts Legacy?

Compatibility with every game build is not guaranteed. The repository records in-game verification for content build 1613387, with additional gameplay validation still pending. Arcantia is in early development; consult the [project status](#project-status), [roadmap](docs/roadmap.md) and release notes for current compatibility and limitations.

## Contributing

Arcantia is free and open source. You can study the code, fork it, modify it and build on it under the project's licenses. Before changing the workspace, review the [development guide](docs/development.md), the [roadmap](docs/roadmap.md) and the repository conventions in [CLAUDE.md](CLAUDE.md). Contributions are licensed under both MIT and Apache 2.0.

## License and legal notice

The project is dual-licensed under the [MIT License](LICENSE-MIT) or [Apache License 2.0](LICENSE-APACHE), at your option.

Arcantia is not Hogwarts Legacy itself and does not distribute the game. All third-party names and trademarks belong to their respective owners. See the [Terms of Use](TERMS-OF-USE.md) and [Legal Notice](LEGAL-NOTICE.md). Portuguese versions: [Termos de Uso](TERMOS-DE-USO.md) · [Aviso Legal](AVISO-LEGAL.md).

---

<div align="center">
  <img src="assets/readme/arcantia-mark.png" width="58" alt="Arcantia project icon">
  <p><strong>Arcantia</strong> · An independent multiplayer project</p>
  <a href="#top">Back to top</a> · <a href="README.pt-BR.md">Português (Brasil)</a>
</div>


### Centralized build output

Generated files live under `builds/`: `target/` is the shared Cargo cache, `cache/`
holds downloaded runtimes, and `launcher/`, `server/`, `server-linux/` are runnable
packages. Developer tools and symbols stay in `builds/target/release` only.
`cargo clean` removes `builds/target`, preserving packaged server data in `builds/server`.
For development, pass `--config builds/server/server.toml` to avoid storing runtime data in the compiler cache. Cargo's internal
`build` directories are required intermediates.

Archives are opt-in: use `build.bat --zip` or `sh ./build.sh --tar` for distribution.
`--out` changes the package destination only; `CARGO_TARGET_DIR` and `--mysql-cache`
allow explicit external caches. Factory templates and active configuration are
separate intentionally: rebuilding preserves the owner's settings and data.
Package binaries are independent of the compiler cache.

Crates, executables, DLL and environment variables now use `arcantia`/`ARCANTIA`.
The protocol, data contexts, scripting API and application directories use Arcantia exclusively.

The Windows build compiles the launcher, mod, dashboard and server by default.
Add `--tools` to also build `arcantia-bot` and `arcantia-sdk-gen`.

Plain `cargo build` also omits developer tools; use `cargo build -p arcantia-bot -p arcantia-sdk-gen` or `--workspace` when needed.
