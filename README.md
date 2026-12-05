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
| `cores/testpattern` | Core de referência que não emula nada (`com.anyconsole.core.testpattern`) | MIT |

Os cores de verdade (GPL) não vão neste repositório: cada um fica no próprio fork, que depende do `core-api`.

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

Sem o seletor de arquivo (só em debug), com uma ROM no armazenamento interno do app:

```powershell
adb push teste.rom /data/local/tmp/teste.rom; adb shell "run-as com.anyconsole mkdir -p files && run-as com.anyconsole cp /data/local/tmp/teste.rom files/"
```

```powershell
adb shell am start -n com.anyconsole/com.anyconsole.shell.GameActivity -d file:///data/user/0/com.anyconsole/files/teste.rom -e com.anyconsole.extra.CORE_PACKAGE com.anyconsole.core.testpattern -e com.anyconsole.extra.CORE_SERVICE com.anyconsole.core.testpattern.TestPatternService
```

## Licenças

O shell usa a PolyForm Shield (arquivo LICENSE da raiz ainda a adicionar). `core-api`, `runtime/ipc` e `cores/testpattern` são MIT.
