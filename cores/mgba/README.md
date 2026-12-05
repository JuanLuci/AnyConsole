# mGBA (plugin libretro)

Plugin do AnyConsole pra Game Boy Advance, Game Boy e Game Boy Color, usando
o core libretro do [mGBA](https://mgba.io) através do
[`libretro-host`](../../libretro-host).

## Licenças

- O código deste módulo (Kotlin, manifesto, script) é MIT, ver [LICENSE](LICENSE).
- O mGBA é de Jeffrey Pfau e colaboradores, sob a **Mozilla Public License 2.0**.
  O APK distribui o `libmgba_libretro.so` sem modificações, compilado de
  <https://github.com/libretro/mgba> no commit
  `1cf9aba08f86ce07e855cb255bfc254c56e24cd8` (fixado em `build-core.ps1`).
  O código-fonte correspondente está nesse endereço; quem distribuir o APK
  precisa manter esse aviso e o link.

## Compilar

Baixa e compila o mGBA (uns 2 minutos):

```powershell
powershell -ExecutionPolicy Bypass -File cores\mgba\build-core.ps1
```

```powershell
.\gradlew.bat :cores:mgba:installDebug
```

ROM de teste (homebrew nosso, MIT, em [`testrom`](testrom)): fundo animado,
quadrado que anda com o direcional, A acende o vermelho e toca 440 Hz, B
acende o verde, L/R mudam o tamanho e Start centraliza.

```powershell
powershell -ExecutionPolicy Bypass -File cores\mgba\testrom\build.ps1
```

O `.so` vai pra `src/main/jniLibs/arm64-v8a/` e não é versionado.

Sem `gba_bios.bin` o mGBA usa a BIOS de alto nível embutida, que roda a grande
maioria dos jogos. O AnyConsole nunca distribui BIOS: quem quiser a original
coloca o arquivo extraído do próprio console na pasta `system` do plugin.
