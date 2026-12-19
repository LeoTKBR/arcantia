# Arcantia Terms of Use

[Português (Brasil)](TERMOS-DE-USO.md) · [Legal Notice](LEGAL-NOTICE.md)

**Version 1.1 — December 18, 2026**

These terms describe Arcantia, its intended purpose and the responsibilities of users, server operators and derivative-project authors. Read these guidelines before using the project. Rights to the code are governed by your choice of the [MIT License](LICENSE-MIT) or [Apache License 2.0](LICENSE-APACHE). Nothing here restricts rights granted by those licenses; the selected license prevails in matters of use, copying, modification and distribution of the code.

## 1. What Arcantia is

Arcantia is an independent mod and toolset for creating and managing multiplayer servers for Hogwarts Legacy. It consists of:

- Dedicated server (`arcantia-server`): shared world, accounts, characters, rules, combat, content and server mods.
- Host dashboard (`arcantia-host`): graphical interface for starting, configuring, moderating and monitoring servers.
- Launcher (`arcantia-launcher`): account and character creation, launching the game through its store and activating the mod.
- Client mod (`arcantia_mod.dll`): a component loaded into the installed game to connect to the selected server.

These components operate on top of the user's installed official game. Arcantia is neither the game nor its client and does not supply, sell or distribute the game, its executables, .pak files, models, textures, audio, text or other game content.

## 2. Free and open source

Arcantia is free and open source, dual-licensed under MIT or Apache 2.0 at your option. Subject to the chosen license, anyone may download, use, study, compile, fork, modify, redistribute and build upon the code, including private and public servers, server mods, original content, tools and derivative projects.

The project's purpose is to support the community and enable customizable multiplayer experiences with friends, subject to applicable law and third-party rights. The maintainers do not sell Arcantia or offer paid versions. Redistributors and derivative authors are responsible for their own activities under the applicable license and law.

Third-party components retain their own licenses. Windows and Linux server packages may include MySQL Community Server under GPLv2, with its license supplied in the `mysql` directory.

## 3. No affiliation

Arcantia is an independent fan project, not affiliated with, endorsed, sponsored or approved by Warner Bros. Games, Avalanche Software, Wizarding World, J.K. Rowling, Epic Games, Valve (Steam), Epic Games Store or any other store or platform.

Hogwarts Legacy, Wizarding World, Harry Potter, Unreal Engine, Steam, Epic Games Store and other referenced trademarks belong to their respective owners. They are used solely to identify the game and platforms with which Arcantia interacts. Such references do not imply partnership or authorization.

## 4. Game requirements and user responsibility

The client mod requires a legitimately installed copy of Hogwarts Legacy. Arcantia does not provide the game. Users are responsible for their own use, compliance with applicable law and game terms, and the rules of servers they join.

## 5. Responsible use and privacy

Arcantia was not designed for the following purposes. The maintainers do not authorize violations of third-party rights or applicable law:

- Circumventing DRM, license checks or other technical protections of the game or stores.
- Piracy, distributing game files or assets, or unlocking paid content without entitlement.
- Interfering with official game services or stores.
- Cheating against others in official game services, modes or features.
- Processing player data without a valid legal basis, transparency or legitimate purpose.

The official distribution is designed without telemetry sent to the maintainers and to direct gameplay data to the server selected by the player. External services, configuration and modifications may change this behavior. Dashboard metrics are intended to remain on the host machine. The server may use public STUN services (Cloudflare and Google) to discover its public IP address; these services can see the source IP. This discovery can be disabled in `server.toml` using `discover_public_ip = false`.

The client mod is designed to operate in the game's process memory without modifying installed game files on disk. Local saves are blocked by default during multiplayer sessions to separate server progress from story-mode progress.

## 6. Third-party servers

Server operators are responsible for their operations, including rules, moderation, player conduct, content, server mods, configuration, player data (accounts, characters, progress, chat and IP addresses), security and backups.

Operators must comply with applicable laws, including Brazil's General Data Protection Law (LGPD, Law No. 13,709/2018) where applicable, and other privacy and child-protection requirements.

The maintainers do not operate third-party servers or have administrative access to them by default, and are not responsible for their operators' decisions or activities, subject to applicable law.

Players should join only trusted servers and avoid reusing passwords from other services.

## 7. Risks

Arcantia is an unofficial mod injected into the game process and interacting with its memory. It may cause crashes, unexpected behavior, loss of progress or saves, and incompatibility after game updates.

Back up your saves before use (typically `%LOCALAPPDATA%\Phoenix\Saved` on Windows). Server operators should back up the server's `data` directory. Use at your own risk.

## 8. Disclaimer of warranties and limitation of liability

Arcantia is provided "as is", without express or implied warranties, including merchantability, fitness for a particular purpose, uninterrupted or error-free operation, game-version compatibility and non-infringement.

To the maximum extent permitted by law, maintainers and contributors are not liable for direct or indirect damages arising from use or inability to use Arcantia, including data or progress loss, computer failures, third-party account suspension, or actions of server operators and players.

This section summarizes, without replacing, the MIT License and sections 7 and 8 of Apache 2.0. Mandatory statutory rights remain unaffected.

## 9. Contributions

Unless expressly stated otherwise, contributions intentionally submitted for inclusion in Arcantia are licensed under MIT or Apache 2.0 at the recipient's option, without additional conditions, consistent with section 5 of Apache 2.0.

By contributing, you represent that you have the right to license your contribution and that it contains no game files or unauthorized third-party material.

## 10. Content and artwork

The repository's interface artwork and icons in `assets/` are created for the project and are intended not to use official franchise names, crests or logos as branding.

Derivative projects, servers and promotional materials must not use official branding in a manner that falsely implies official status or authorization. Nominative references identifying the compatible game remain subject to applicable law.

Server authors retain their rights in original content, configurations and mods, subject to applicable third-party rights and licenses.

## 11. Changes

Each version of these terms is dated and recorded in the repository history. The version accompanying a distribution applies to that copy; the repository contains the current version for current code. Changes do not retroactively restrict rights granted by the software licenses.

If a provision is invalid, the remaining provisions continue to apply to the extent permitted by law.

## 12. Contact

Contact the maintainers through the [public project repository](https://github.com/LeoTKBR/arcantia). No contact email is designated. Do not post personal information, passwords or player data publicly.

If the translations differ, the Brazilian Portuguese version prevails, subject to applicable law and the software licenses.
