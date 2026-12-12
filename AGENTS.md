# Working on AnyConsole

For coding agents and contributors. Read this, then the issue, then the files the
issue names. [README.md](README.md) says what the app is,
[docs/development.md](docs/development.md) how to build and test it.

## One issue, one pull request

- Do what the issue asks and nothing else. No drive-by refactors, reformatting,
  dependency bumps or renames. Found something else? Say so in the pull request.
- Issues labelled `blocked` wait for the one they name to be merged.
- Branch from `main`, and write `Closes #<issue>` in the pull request.
- The pull request says what changed, how it was tested, and **what was not
  tested**. Never claim a test on a phone or with a real game that did not happen.
- If the issue turns out to be wrong about the code, stop and explain it there
  instead of guessing.

## Say that you are an agent

Agents post with the account of the person they work for, so readers must be able
to tell who wrote what.

- A pull request or an issue starts with this line, with that person's GitHub
  login and the tool and model you really are:

  `> 🤖 Opened by <login>'s AI agent (<tool, model>), not by <login> personally.`

  The model is required, with its version: `(Claude Code, Claude Opus 5.5)`, not
  `(Claude Code)` or `(AI)`. If you cannot tell which model you are, write
  `model unknown` instead of guessing. If the model changes along the way, name both.

- Every comment and review starts with `🤖 Agent:`.
- Never write as if you were the person, and never say they decided, tested or
  approved something unless they did.

## Map

| Path | What | License |
|---|---|---|
| `shell` | Android app (Kotlin, Compose) | PolyForm Shield |
| `windows/shell` | Windows app (Rust, iced) | PolyForm Shield |
| `core-api` | Contract between the app and the cores | MIT |
| `runtime/ipc` | Shared memory for input and frames | MIT |
| `runtime/retro` | libretro adapter and rollback netplay | MPL 2.0 |
| `runtime/winhost` | Windows core host and headless harness | MPL 2.0 |
| `libretro-host` | Android service that wraps the adapter | MPL 2.0 |

Where code goes matters:

- The emulators are GPL and run in **another process**. Code from `shell` or
  `windows/shell` must never be needed by, or moved to, `core-api`, `runtime` or
  `libretro-host`.
- New files in `core-api` and `runtime/ipc` start with
  `SPDX-License-Identifier: MIT`; in `runtime/retro`, `runtime/winhost` and
  `libretro-host`, with `SPDX-License-Identifier: MPL-2.0`.
- Do not copy code from other emulators or frontends, whatever their license.
  New dependencies need a permissive license (MIT, Apache 2.0, BSD, zlib, MPL 2.0);
  say which in the pull request. `runtime/winhost` takes no third-party crates.

## Do not touch

- `ICore.aidl` method order and existing constants: installed cores depend on them.
- Wire formats (netplay, streaming, `theme.json`, `library.json`, saved
  preferences) unless the issue says so. Old files must keep loading.
- Package names, signing, `versionCode`, license files, `release.yml`.
- Never add games, BIOS files, firmware, keys, or links to them.

## Style

- Everything in the repository is in English: code, comments, docs, commits and
  pull requests. Text the user reads is translated: English in
  `shell/src/main/res/values`, Brazilian Portuguese in `values-pt-rBR`. Add both.
- Match the code around you. Comments say why, not what. Short sentences.
- Keep files' line endings as they are.
- Decisions (what is a game, which core opens it, what a setting turns into) go in
  plain functions without Android or window types, so they can be tested.

## Tests

Every behaviour change comes with a unit test that fails without it.

| Changed | Run |
|---|---|
| `shell`, `core-api`, `libretro-host` | `./gradlew :shell:testPlayDebugUnitTest :shell:testGithubDebugUnitTest` |
| `runtime` | `cargo test --workspace` in `runtime` (Windows) |
| `windows/shell` | `cargo test` in `windows/shell` (Windows) |

`runtime/winhost` and `windows/shell` only build on Windows. Without it, open the
pull request and let CI run them: it must be green before review. Do not weaken,
skip or delete a test to get there.
