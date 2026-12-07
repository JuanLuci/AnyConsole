# LRPS2 (plugin libretro)

Plugin do AnyConsole pra ps2, usando o core libretro do
[LRPS2](https://github.com/libretro/ps2) através do [`libretro-host`](../../libretro-host).

Precisa da BIOS do PS2 do usuário em `pcsx2/bios` na pasta de sistema.

**Ainda não rodou num aparelho.** Usa o caminho GLES do adaptador (`runtime/retro/src/hw.rs`), que já rodou num aparelho com o PPSSPP.

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts) é MIT, ver [LICENSE](LICENSE).
- O LRPS2 é de seus autores, sob a **GNU General Public License 3.0** (GPL-3.0; o PCSX2 é GPLv3 ou posterior). O APK distribui o
  `libpcsx2_libretro.so`, compilado de <https://github.com/libretro/ps2> no commit `528014fc3fc4e462856777ba9ea2aa033cf82abc`
  (fixado em `build-core.ps1`, com a mesma receita do buildbot do libretro), com uma modificação nossa: o patch
  que está dentro do `build-core.ps1` (o core lê o serial do jogo no disco depois de carregar um estado salvo). Quem distribuir o APK
  precisa oferecer o código-fonte correspondente (esse endereço e commit) e
  manter este aviso.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do LRPS2.

## Compilar

É um build grande (submódulos, C++ pesado): roda no CI do GitHub, num job
por core, e o `.so` sai no artefato `core-lrps2` do workflow Android. Pra rodar
fora do CI: git, o Android NDK 28.2, CMake e Ninja (ou só o NDK, nos cores
de ndk-build), e PowerShell 7.

```powershell
pwsh -File cores\lrps2\build-core.ps1 -Jobs 4
```

```powershell
.\gradlew.bat :cores:lrps2:installDebug
```
