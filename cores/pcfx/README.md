# Beetle PC-FX (plugin libretro)

Plugin do AnyConsole pra PC-FX, usando o core libretro do
[Beetle PC-FX](https://github.com/libretro/beetle-pcfx-libretro) através do [`libretro-host`](../../libretro-host).

Precisa da BIOS do PC-FX (pcfx.rom) na pasta de sistema: o AnyConsole instala quando você adiciona o arquivo.

**Ainda não rodou num aparelho.**

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts) é MIT, ver [LICENSE](LICENSE).
- O Beetle PC-FX é de seus autores, sob a **GNU General Public License 2.0** (GPL-2.0). O APK distribui o
  `libmednafen_pcfx_libretro.so`, compilado sem modificações de <https://github.com/libretro/beetle-pcfx-libretro> no commit `c1650bad5fbdcc3c3ccd45e29e3983e1ccf16cff`
  (fixado em `build-core.ps1`, com a receita do buildbot do libretro). Quem distribuir o APK
  precisa oferecer o código-fonte correspondente (esse endereço e commit) e
  manter este aviso.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do Beetle PC-FX.

## Compilar

Roda no CI do GitHub (o `.so` sai no artefato `core-pcfx` do workflow
Android) ou no PC, com git, o Android NDK 28.2 e PowerShell 7.

```powershell
pwsh -File cores/pcfx/build-core.ps1 -Jobs 4
```
