# ProSystem (plugin libretro)

Plugin do AnyConsole pra Atari 7800, usando o core libretro do
[ProSystem](https://github.com/libretro/prosystem-libretro) através do [`libretro-host`](../../libretro-host).

A BIOS (`7800 BIOS (U).rom`) é opcional.

**Ainda não rodou num aparelho.**

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts) é MIT, ver [LICENSE](LICENSE).
- O ProSystem é de seus autores, sob a **GNU General Public License 2.0** (GPL-2.0). O APK distribui o
  `libprosystem_libretro.so`, compilado sem modificações de <https://github.com/libretro/prosystem-libretro> no commit `8a88014287c7a01cd568067e5a557d0a2b2a051f`
  (fixado em `build-core.ps1`, com a receita do buildbot do libretro). Quem distribuir o APK
  precisa oferecer o código-fonte correspondente (esse endereço e commit) e
  manter este aviso.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do ProSystem.

## Compilar

Roda no CI do GitHub (o `.so` sai no artefato `core-prosystem` do workflow
Android) ou no PC, com git, o Android NDK 28.2 e PowerShell 7.

```powershell
pwsh -File cores/prosystem/build-core.ps1 -Jobs 4
```
