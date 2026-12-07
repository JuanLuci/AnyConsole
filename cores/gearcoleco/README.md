# Gearcoleco (plugin libretro)

Plugin do AnyConsole pra ColecoVision, usando o core libretro do
[Gearcoleco](https://github.com/drhelius/Gearcoleco) através do [`libretro-host`](../../libretro-host).

Precisa da BIOS do ColecoVision (colecovision.rom) na pasta de sistema: o AnyConsole instala quando você adiciona o arquivo.

**Ainda não rodou num aparelho.**

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts) é MIT, ver [LICENSE](LICENSE).
- O Gearcoleco é de seus autores, sob a **GNU General Public License 3.0** (GPL-3.0). O APK distribui o
  `libgearcoleco_libretro.so`, compilado sem modificações de <https://github.com/drhelius/Gearcoleco> no commit `bfe7d3109ca23b0f677362d45331985a67f5cad5`
  (fixado em `build-core.ps1`, com a receita do buildbot do libretro). Quem distribuir o APK
  precisa oferecer o código-fonte correspondente (esse endereço e commit) e
  manter este aviso.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do Gearcoleco.

## Compilar

Roda no CI do GitHub (o `.so` sai no artefato `core-gearcoleco` do workflow
Android) ou no PC, com git, o Android NDK 28.2 e PowerShell 7.

```powershell
pwsh -File cores/gearcoleco/build-core.ps1 -Jobs 4
```
