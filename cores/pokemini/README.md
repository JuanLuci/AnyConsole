# PokeMini (plugin libretro)

Plugin do AnyConsole pra Pokémon mini, usando o core libretro do
[PokeMini](https://github.com/libretro/PokeMini) através do [`libretro-host`](../../libretro-host).

A BIOS (`bios.min`) é opcional: o core tem uma livre.

**Ainda não rodou num aparelho.**

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts) é MIT, ver [LICENSE](LICENSE).
- O PokeMini é de seus autores, sob a **GNU General Public License 3.0** (GPL-3.0). O APK distribui o
  `libpokemini_libretro.so`, compilado sem modificações de <https://github.com/libretro/PokeMini> no commit `132111b76343559860532a1ccc094f93f1ed5650`
  (fixado em `build-core.ps1`, com a receita do buildbot do libretro). Quem distribuir o APK
  precisa oferecer o código-fonte correspondente (esse endereço e commit) e
  manter este aviso.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do PokeMini.

## Compilar

Roda no CI do GitHub (o `.so` sai no artefato `core-pokemini` do workflow
Android) ou no PC, com git, o Android NDK 28.2 e PowerShell 7.

```powershell
pwsh -File cores/pokemini/build-core.ps1 -Jobs 4
```
