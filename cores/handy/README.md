# Handy (plugin libretro)

Plugin do AnyConsole pra Atari Lynx, usando o core libretro do
[Handy](https://github.com/libretro/libretro-handy) através do [`libretro-host`](../../libretro-host).

Precisa da BIOS do Atari Lynx (lynxboot.img) na pasta de sistema: o AnyConsole instala quando você adiciona o arquivo.

**Ainda não rodou num aparelho.**

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts) é MIT, ver [LICENSE](LICENSE).
- O Handy é de seus autores, sob a **licença zlib** (Zlib). O APK distribui o
  `libhandy_libretro.so`, compilado sem modificações de <https://github.com/libretro/libretro-handy> no commit `bc55d462f0b2d6b073ea93dc552ebd73cec60fd1`
  (fixado em `build-core.ps1`, com a receita do buildbot do libretro). Quem distribuir o APK
  precisa oferecer o código-fonte correspondente (esse endereço e commit) e
  manter este aviso.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do Handy.

## Compilar

Roda no CI do GitHub (o `.so` sai no artefato `core-handy` do workflow
Android) ou no PC, com git, o Android NDK 28.2 e PowerShell 7.

```powershell
pwsh -File cores/handy/build-core.ps1 -Jobs 4
```
