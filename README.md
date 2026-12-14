# emu-launcher

[![CI](https://github.com/RealmRevival/emu-launcher/actions/workflows/ci.yml/badge.svg)](https://github.com/RealmRevival/emu-launcher/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/emu-launcher-core?label=crates.io)](https://crates.io/crates/emu-launcher-core)
[![docs.rs](https://img.shields.io/docsrs/emu-launcher-core?label=docs.rs)](https://docs.rs/emu-launcher-core)
[![License: AGPL-3.0](https://img.shields.io/badge/license-AGPL--3.0-blue)](LICENSE)

Build a Windows launcher in Rust with [GPUI](https://www.gpui.rs/). The kit handles configuration, server processes, updates and shared controls. Each game supplies its theme, client startup, options and GM commands.

## Launcher gallery

[TERA Online](https://github.com/RealmRevival/tera-server-emulator) and [Dark Blood Online](https://github.com/RealmRevival/darkblood-server-emulator) use the same shell. Select an image to see it at full size.

| TERA Online · News & Server | Dark Blood Online · News & Server |
| :---: | :---: |
| [![TERA changelog and connection controls](https://raw.githubusercontent.com/RealmRevival/emu-launcher/main/docs/screenshots/tera.png)](https://raw.githubusercontent.com/RealmRevival/emu-launcher/main/docs/screenshots/tera.png) | [![Dark Blood changelog and connection controls](https://raw.githubusercontent.com/RealmRevival/emu-launcher/main/docs/screenshots/darkblood.png)](https://raw.githubusercontent.com/RealmRevival/emu-launcher/main/docs/screenshots/darkblood.png) |

<details>
<summary>Compare server options and client patches</summary>

| TERA Online · Server Options | Dark Blood Online · Patches & Hacks |
| :---: | :---: |
| [![TERA configuration panel](https://raw.githubusercontent.com/RealmRevival/emu-launcher/main/docs/screenshots/tera-options.png)](https://raw.githubusercontent.com/RealmRevival/emu-launcher/main/docs/screenshots/tera-options.png) | [![Dark Blood configuration panel](https://raw.githubusercontent.com/RealmRevival/emu-launcher/main/docs/screenshots/darkblood-options.png)](https://raw.githubusercontent.com/RealmRevival/emu-launcher/main/docs/screenshots/darkblood-options.png) |

</details>

*These previews use the actual GPUI views rendered in a headless test with default settings and no game client connected.*

## Install

```toml
[dependencies]
emu-launcher-core = "0.4"
emu-launcher-ui = "0.4"
gpui = { version = "=0.2.2", default-features = false }
```

The game and the kit must use the same `gpui` version. Windows only for now (the process and update services use Windows APIs).

## What is in it

| Crate | Contents |
| :--- | :--- |
| [`emu-launcher-core`](https://crates.io/crates/emu-launcher-core) | No GUI. JSON configuration with atomic, field-preserving writes; an ordered INI document; changelog from Git with Conventional Commit type, scope and author; TCP latency probes; the managed server process (log tail, stop, kill); option specs (toggle, number with presets, text); a GM command catalog with parameters, examples, `;` macros and pins; **self-update from GitHub Releases**; the `Brand` and `ClientLauncher` contracts. |
| [`emu-launcher-ui`](https://crates.io/crates/emu-launcher-ui) | GPUI. `Theme` color tokens installed as a global, styled components, a single-line `TextInput` (selection, clipboard, IME, Tab focus), the window shell (header, accent rule, body, play bar), `OptionsPanel` and `GmConsole`. |

A game supplies a `Brand`, a `Theme`, a `ClientLauncher` for its client, its option specs and its GM catalog:

```rust
use emu_launcher_core::Brand;
use emu_launcher_ui::Theme;

let brand = Brand {
    title: "MY GAME".into(),
    subtitle: "OFFLINE SERVER EMULATOR".into(),
    window_title: "My Game Launcher".into(),
    play_label: "PLAY".into(),
};
gpui::Application::new().run(move |cx| {
    emu_launcher_ui::init(cx, Theme { accent: 0xC82333, accent_hover: 0xE02F40, ..Theme::default() });
    // Open a window whose root view renders shell::header, shell::body and shell::footer.
});
```

[`tera-launcher`](https://github.com/RealmRevival/tera-server-emulator/tree/main/crates/launcher) is a complete example.

<details>
<summary><b>Theming</b></summary>

Every color comes from `Theme`; a game overrides only the fields it wants and keeps the defaults for the rest (backgrounds, borders, buttons, accent, gold, text levels, links and the ok/warn/err status colors). `emu_launcher_ui::init` installs it as a GPUI global, and components read it through `cx.theme()`.

</details>

<details>
<summary><b>Self-update</b></summary>

A game publishes, per release on GitHub, `<package>-<version>-windows-x64-setup.exe`, `<package>-<version>-windows-x64-portable.zip` (one top-level folder) and `SHA256SUMS.txt`.

1. At start: `update::remove_leftovers(install_dir, protected)`, then `update::latest(&source, &version)` in the background. A pre-release build follows the pre-release channel.
2. To install: `update::download_verified` fetches the package matching `update::install_kind` (installer when an Inno Setup uninstaller sits next to the executable, portable otherwise) and checks it against `SHA256SUMS.txt`.
3. Then either `run_installer` (silent) and exit, or `apply_portable` (renames running files to `*.old`, never writes the protected data folders) and `restart`.

</details>

<details>
<summary><b>Working on the kit and a game at the same time</b></summary>

Clone this repository next to the game and add a **local, untracked** `.cargo/config.toml` in the game repository:

```toml
[patch.crates-io]
emu-launcher-core = { path = "../emu-launcher/crates/emu-launcher-core" }
emu-launcher-ui = { path = "../emu-launcher/crates/emu-launcher-ui" }
```

A game that still depends on a Git tag patches `[patch."https://github.com/RealmRevival/emu-launcher"]` instead. Remove the override and depend on a released version before publishing the game.

</details>

## Development

Rust 1.93 or later on Windows.

```powershell
cargo fmt --all --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

## Releases

Changes are listed in [CHANGELOG.md](CHANGELOG.md). Tagging `vX.Y.Z` (matching the workspace version) on `main` runs the publish workflow: it creates the GitHub release from the changelog and publishes both crates to crates.io through Trusted Publishing. See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

GNU AGPL-3.0-only. See [LICENSE](LICENSE).
