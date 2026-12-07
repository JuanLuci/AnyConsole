# ARMSX2 (plugin libretro)

Plugin do AnyConsole pra PS2, usando o core libretro do
[ARMSX2](https://github.com/ARMSX2/ARMSX2) (`armsx2_libretro`, um fork do
PCSX2 feito pra ARM, com recompiladores arm64 nativos e correções pra GPU de
celular) através do [`libretro-host`](../../libretro-host).

- Só Vulkan: o core usa o Vulkan do adaptador (`runtime/retro/src/hwvk.rs`)
  pela interface de negociação do libretro.
- Precisa da BIOS do PS2 do usuário em `pcsx2/bios` na pasta de sistema.
- A pasta `resources` do ARMSX2 (shaders, `GameIndex.yaml`, fontes) vem no APK
  e é copiada pra `pcsx2/resources` antes do primeiro jogo.

**Ainda não rodou num aparelho.** O próprio ARMSX2 marca o core libretro como experimental.

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts) é MIT, ver [LICENSE](LICENSE).
- O ARMSX2 é de seus autores (equipe do PCSX2 e do ARMSX2), sob a **GNU General Public License 3.0**
  (GPL-3.0). O APK distribui o `libarmsx2_libretro.so` e a pasta `resources`, compilados sem
  modificações de <https://github.com/ARMSX2/ARMSX2> no commit `7bca8f4e6487115fb4305c0cb93794537a909382`
  (fixado em `build-core.ps1`, com a receita Android do `.gitlab-ci.yml` do próprio ARMSX2).
  Quem distribuir o APK precisa oferecer o código-fonte correspondente (esse endereço e commit) e
  manter este aviso.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do ARMSX2.

## Compilar

Build grande (dependências do zero, depois o PCSX2): roda no CI do GitHub, no
Linux, e o `.so` sai no artefato `core-armsx2` do workflow Android. Fora do
CI: Linux, git, CMake, Ninja, o Android NDK 29.0 e PowerShell 7.

```powershell
pwsh -File cores/armsx2/build-core.ps1 -Jobs 4
```
