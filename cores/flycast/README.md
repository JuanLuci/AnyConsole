# Flycast (plugin libretro)

Plugin do AnyConsole pra dc, usando o core libretro do
[Flycast](https://github.com/flyinghead/flycast) através do [`libretro-host`](../../libretro-host).

Roda sem BIOS (HLE). Com `dc_boot.bin` e `dc_flash.bin` do usuário em `system/dc`, usa a BIOS de verdade.

**Ainda não rodou num aparelho.** Usa o caminho GLES do adaptador (`runtime/retro/src/hw.rs`), que já rodou num aparelho com o PPSSPP.

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts) é MIT, ver [LICENSE](LICENSE).
- O Flycast é de seus autores, sob a **GNU General Public License 2.0** (GPL-2.0). O APK distribui o
  `libflycast_libretro.so`, compilado sem modificações de <https://github.com/flyinghead/flycast> no commit `9f4baa92a4fb9c9390e0e04f786a4a46284847aa`
  (fixado em `build-core.ps1`, com a mesma receita do buildbot do libretro). Quem distribuir o APK
  precisa oferecer o código-fonte correspondente (esse endereço e commit) e
  manter este aviso.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do Flycast.

## Compilar

É um build grande (submódulos, C++ pesado): roda no CI do GitHub, num job
por core, e o `.so` sai no artefato `core-flycast` do workflow Android. Pra rodar
fora do CI: git, o Android NDK 28.2, CMake e Ninja (ou só o NDK, nos cores
de ndk-build), e PowerShell 7.

```powershell
pwsh -File cores\flycast\build-core.ps1 -Jobs 4
```

```powershell
.\gradlew.bat :cores:flycast:installDebug
```
