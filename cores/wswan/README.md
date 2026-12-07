# Beetle Cygne (plugin libretro)

Plugin do AnyConsole pra WonderSwan e WonderSwan Color, usando o core libretro do
[Beetle Cygne](https://github.com/libretro/beetle-wswan-libretro) através do [`libretro-host`](../../libretro-host).

**Ainda não rodou num aparelho.**

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts) é MIT, ver [LICENSE](LICENSE).
- O Beetle Cygne é de seus autores, sob a **GNU General Public License 2.0** (GPL-2.0). O APK distribui o
  `libmednafen_wswan_libretro.so`, compilado sem modificações de <https://github.com/libretro/beetle-wswan-libretro> no commit `4b01295838ea89e3f1355bbe4cb5cf98aa6108cd`
  (fixado em `build-core.ps1`, com a receita do buildbot do libretro). Quem distribuir o APK
  precisa oferecer o código-fonte correspondente (esse endereço e commit) e
  manter este aviso.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do Beetle Cygne.

## Compilar

Roda no CI do GitHub (o `.so` sai no artefato `core-wswan` do workflow
Android) ou no PC, com git, o Android NDK 28.2 e PowerShell 7.

```powershell
pwsh -File cores/wswan/build-core.ps1 -Jobs 4
```
