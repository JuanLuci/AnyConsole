# Virtual Jaguar (plugin libretro)

Plugin do AnyConsole pra Atari Jaguar, usando o core libretro do
[Virtual Jaguar](https://github.com/libretro/virtualjaguar-libretro) através do [`libretro-host`](../../libretro-host).

Só cartuchos (o Jaguar CD não). A BIOS (`jagboot.rom`) é opcional.

**Ainda não rodou num aparelho.**

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts) é MIT, ver [LICENSE](LICENSE).
- O Virtual Jaguar é de seus autores, sob a **GNU General Public License 3.0** (GPL-3.0). O APK distribui o
  `libvirtualjaguar_libretro.so`, compilado sem modificações de <https://github.com/libretro/virtualjaguar-libretro> no commit `941e0e3f3247544f1b769847f26e87fd86755d5b`
  (fixado em `build-core.ps1`, com a receita do buildbot do libretro). Quem distribuir o APK
  precisa oferecer o código-fonte correspondente (esse endereço e commit) e
  manter este aviso.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do Virtual Jaguar.

## Compilar

Roda no CI do GitHub (o `.so` sai no artefato `core-virtualjaguar` do workflow
Android) ou no PC, com git, o Android NDK 28.2 e PowerShell 7.

```powershell
pwsh -File cores/virtualjaguar/build-core.ps1 -Jobs 4
```
