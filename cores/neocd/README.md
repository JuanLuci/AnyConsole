# NeoCD (plugin libretro)

Plugin do AnyConsole pra Neo Geo CD, usando o core libretro do
[NeoCD](https://github.com/libretro/neocd_libretro) através do [`libretro-host`](../../libretro-host).

Precisa da BIOS do Neo Geo CD (front-sp1.bin, top-sp1.bin ou neocd.bin, mais a 000-lo.lo) na pasta de sistema (`neocd/`): o AnyConsole instala quando você adiciona o arquivo.

**Ainda não rodou num aparelho.**

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts) é MIT, ver [LICENSE](LICENSE).
- O NeoCD é de seus autores, sob a **GNU Lesser General Public License 3.0** (LGPL-3.0). O APK distribui o
  `libneocd_libretro.so`, compilado sem modificações de <https://github.com/libretro/neocd_libretro> no commit `b1e04c738cb48a1dae0574b8877f6a116d270ca1`
  (fixado em `build-core.ps1`, com a receita do buildbot do libretro). Quem distribuir o APK
  precisa oferecer o código-fonte correspondente (esse endereço e commit) e
  manter este aviso.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do NeoCD.

## Compilar

Roda no CI do GitHub (o `.so` sai no artefato `core-neocd` do workflow
Android) ou no PC, com git, o Android NDK 28.2 e PowerShell 7.

```powershell
pwsh -File cores/neocd/build-core.ps1 -Jobs 4
```
