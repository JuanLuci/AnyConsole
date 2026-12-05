# AnyConsole

Shell que junta emuladores open source (cada um num processo/APK separado) em Android e Windows, com configuração automática por aparelho como diferencial.

- [Contexto e decisões](docs/contexto.md)
- [core-api](core-api): contrato de IPC entre shell e cores (MIT)

## Estrutura

| Módulo | O que é | Licença |
|---|---|---|
| `shell` | App Android (`com.anyconsole`; flavor `github` vira `com.anyconsole.github`) | PolyForm Shield |
| `core-api` | Contrato AIDL, `InputChannel` (Kotlin) e `include/anyconsole_ipc.h` (C) | MIT |
| `runtime/ipc` | Crate Rust do canal de input por shared memory; vira `libanyconsole_ipc.so` dentro do `core-api` | MIT |
| `runtime/retro` | Adaptador libretro em Rust; vira `libanyconsole_retro.so` dentro do `libretro-host` | MIT |
| `libretro-host` | Biblioteca Android que transforma um core libretro em plugin (`LibretroCoreService`) | MIT |
| `cores/testpattern` | Core de referência que não emula nada (`com.anyconsole.core.testpattern`) | MIT |
| `cores/mgba` | Plugin GBA/GB/GBC com o core libretro do mGBA (`com.anyconsole.core.mgba`); o `.so` é compilado por `build-core.ps1` | MIT (o mGBA é MPL 2.0) |

O código dos emuladores não vai neste repositório: cores GPL ficam no próprio fork, que depende do `core-api`; cores libretro são compilados do repositório deles por um script (ex.: `cores/mgba/build-core.ps1`) e não são versionados.

## Compilar e testar

Requisitos: JDK 17+, Android SDK 36 com NDK 28.2 (o `local.properties` aponta pro SDK), Rust com o target `aarch64-linux-android` e o `cargo-ndk`:

```powershell
rustup target add aarch64-linux-android
```

```powershell
cargo install cargo-ndk
```

O Gradle chama o `cargo ndk` sozinho antes de compilar o `core-api`. Testes da crate no PC:

```powershell
cargo test --manifest-path runtime\Cargo.toml
```

Compilar tudo:

```powershell
.\gradlew.bat assembleDebug
```

Instalar no aparelho (depuração USB ligada):

```powershell
.\gradlew.bat :shell:installPlayDebug :cores:testpattern:installDebug
```

Abra o AnyConsole, toque em "AnyConsole Test Pattern" e escolha qualquer arquivo como ROM.

Plugin mGBA (precisa de CMake e Ninja no PATH pro `build-core.ps1`) e a ROM de teste, um homebrew nosso em `cores/mgba/testrom`:

```powershell
powershell -ExecutionPolicy Bypass -File cores\mgba\build-core.ps1
```

```powershell
powershell -ExecutionPolicy Bypass -File cores\mgba\testrom\build.ps1
```

```powershell
.\gradlew.bat :cores:mgba:installDebug
```

Sem o seletor de arquivo (só em debug), com uma ROM no armazenamento interno do app:

```powershell
adb push teste.rom /data/local/tmp/teste.rom; adb shell "run-as com.anyconsole mkdir -p files && run-as com.anyconsole cp /data/local/tmp/teste.rom files/"
```

```powershell
adb shell am start -n com.anyconsole/com.anyconsole.shell.GameActivity -d file:///data/user/0/com.anyconsole/files/teste.rom -e com.anyconsole.extra.CORE_PACKAGE com.anyconsole.core.testpattern -e com.anyconsole.extra.CORE_SERVICE com.anyconsole.core.testpattern.TestPatternService
```

## Licenças

O shell usa a PolyForm Shield (arquivo LICENSE da raiz ainda a adicionar). `core-api`, `runtime/*`, `libretro-host` e os módulos em `cores/` são MIT. Os emuladores mantêm a licença deles (o mGBA é MPL 2.0, ver `cores/mgba/README.md`).
