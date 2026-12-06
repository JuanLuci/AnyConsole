# Dolphin (plugin libretro)

Plugin do AnyConsole pra gc, wii, usando o core libretro do
[Dolphin](https://github.com/libretro/dolphin) através do [`libretro-host`](../../libretro-host).

Não precisa de BIOS. A pasta `Data/Sys` do Dolphin (configurações por jogo, shaders, fontes) vai no APK e o adaptador copia pra `dolphin-emu/Sys` na pasta de sistema antes do primeiro jogo. Dois serviços no mesmo APK, GameCube e Wii, pra biblioteca separar os consoles; um `.iso` vai pra um ou outro pelo conteúdo.

**Ainda não rodou num aparelho.** Usa o caminho GLES do adaptador (`runtime/retro/src/hw.rs`), que já rodou num aparelho com o PPSSPP.

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts) é MIT, ver [LICENSE](LICENSE).
- O Dolphin é de seus autores, sob a **GNU General Public License 2.0 ou posterior** na maior parte do código; o conjunto, segundo o próprio projeto, é compatível com a **GPLv3**, que é a licença do binário. O APK distribui o
  `libdolphin_libretro.so`, compilado sem modificações de <https://github.com/libretro/dolphin> no commit `ef51acdf9160f57da0222c2f9a705b685b5690a5`
  (fixado em `build-core.ps1`, com a mesma receita do buildbot do libretro). Quem distribuir o APK
  precisa oferecer o código-fonte correspondente (esse endereço e commit) e
  manter este aviso.
- Os arquivos de dados em `assets/system/` (gerados pelo `build-core.ps1`) são do mesmo projeto, no mesmo commit, sob a mesma licença.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do Dolphin.

## Compilar

É um build grande (submódulos, C++ pesado): roda no CI do GitHub, num job
por core, e o `.so` sai no artefato `core-dolphin` do workflow Android. Pra rodar
fora do CI: git, o Android NDK 28.2, CMake e Ninja (ou só o NDK, nos cores
de ndk-build), e PowerShell 7.

```powershell
pwsh -File cores\dolphin\build-core.ps1 -Jobs 4
```

```powershell
.\gradlew.bat :cores:dolphin:installDebug
```
