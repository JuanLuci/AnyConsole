# Beetle NGP (plugin libretro)

Plugin do AnyConsole pra Neo Geo Pocket e Pocket Color, usando o core libretro do
[Beetle NGP](https://github.com/libretro/beetle-ngp-libretro) através do [`libretro-host`](../../libretro-host).

**Ainda não rodou num aparelho.**

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts) é MIT, ver [LICENSE](LICENSE).
- O Beetle NGP é de seus autores, sob a **GNU General Public License 2.0** (GPL-2.0). O APK distribui o
  `libmednafen_ngp_libretro.so`, compilado sem modificações de <https://github.com/libretro/beetle-ngp-libretro> no commit `a50d5ac288a81f2104ddf43195a4efdd15c72227`
  (fixado em `build-core.ps1`, com a receita do buildbot do libretro). Quem distribuir o APK
  precisa oferecer o código-fonte correspondente (esse endereço e commit) e
  manter este aviso.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do Beetle NGP.

## Compilar

Roda no CI do GitHub (o `.so` sai no artefato `core-ngp` do workflow
Android) ou no PC, com git, o Android NDK 28.2 e PowerShell 7.

```powershell
pwsh -File cores/ngp/build-core.ps1 -Jobs 4
```
