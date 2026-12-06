# PPSSPP (plugin libretro)

Plugin do AnyConsole pra psp, usando o core libretro do
[PPSSPP](https://github.com/hrydgard/ppsspp) através do [`libretro-host`](../../libretro-host).

Não precisa de BIOS. Os arquivos de `assets/` do PPSSPP (fontes do flash0, atlas da interface, `compat.ini`) vão no APK e o adaptador copia pra pasta de sistema (`PPSSPP/`) antes do primeiro jogo.

Usa o caminho GLES do adaptador (`runtime/retro/src/hw.rs`). Testado num POCO F6 Pro (06/12/2026, com o `.so` do buildbot no mesmo commit): os homebrews `HelloWorldPSP` e `blend` rodam com a imagem certa.

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts) é MIT, ver [LICENSE](LICENSE).
- O PPSSPP é de seus autores, sob a **GNU General Public License 2.0 ou posterior** (GPL-2.0-or-later). O APK distribui o
  `libppsspp_libretro.so`, compilado sem modificações de <https://github.com/hrydgard/ppsspp> no commit `ad7d2994573f1778f20d14fb0f503e4a87c9015d`
  (fixado em `build-core.ps1`, com a mesma receita do buildbot do libretro). Quem distribuir o APK
  precisa oferecer o código-fonte correspondente (esse endereço e commit) e
  manter este aviso.
- Os arquivos de dados em `assets/system/` (gerados pelo `build-core.ps1`) são do mesmo projeto, no mesmo commit, sob a mesma licença.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do PPSSPP.

## Compilar

É um build grande (submódulos, C++ pesado): roda no CI do GitHub, num job
por core, e o `.so` sai no artefato `core-ppsspp` do workflow Android. Pra rodar
fora do CI: git, o Android NDK 28.2, CMake e Ninja (ou só o NDK, nos cores
de ndk-build), e PowerShell 7.

```powershell
pwsh -File cores\ppsspp\build-core.ps1 -Jobs 4
```

```powershell
.\gradlew.bat :cores:ppsspp:installDebug
```
