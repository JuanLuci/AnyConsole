# ClownMDEmu (plugin libretro)

Plugin do AnyConsole pra Mega CD, usando o core libretro do
[ClownMDEmu](https://github.com/Clownacy/clownmdemu-libretro) através do [`libretro-host`](../../libretro-host).

Roda Mega CD sem BIOS (o ClownMDEmu tem a dele). Aqui ele só abre discos: cartucho de Mega Drive continua no BlastEm.

**Ainda não rodou num aparelho.**

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts) é MIT, ver [LICENSE](LICENSE).
- O ClownMDEmu é de seus autores, sob a **GNU Affero General Public License 3.0 ou posterior** (AGPL-3.0-or-later). O APK distribui o
  `libclownmdemu_libretro.so`, compilado sem modificações de <https://github.com/Clownacy/clownmdemu-libretro> no commit `a4e557c73258e890fd94542d88c6249d8d98ed75`
  (fixado em `build-core.ps1`, com a receita do buildbot do libretro). Quem distribuir o APK
  precisa oferecer o código-fonte correspondente (esse endereço e commit) e
  manter este aviso.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do ClownMDEmu.

## Compilar

Roda no CI do GitHub (o `.so` sai no artefato `core-clownmdemu` do workflow
Android) ou no PC, com git, o Android NDK 28.2, CMake e Ninja e PowerShell 7.

```powershell
pwsh -File cores/clownmdemu/build-core.ps1 -Jobs 4
```
