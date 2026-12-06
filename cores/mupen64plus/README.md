# Mupen64Plus-Next (plugin libretro)

Plugin do AnyConsole pra n64, usando o core libretro do
[Mupen64Plus-Next](https://github.com/libretro/mupen64plus-libretro-nx) através do [`libretro-host`](../../libretro-host).

Não precisa de BIOS. Build `gles3` do buildbot (GLideN64 em GLES 3).

**Ainda não rodou num aparelho.** Usa o caminho GLES do adaptador (`runtime/retro/src/hw.rs`), que já rodou num aparelho com o PPSSPP.

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts) é MIT, ver [LICENSE](LICENSE).
- O Mupen64Plus-Next é de seus autores, sob a **GNU General Public License 2.0** (GPL-2.0; partes, como o GLideN64, também GPLv2, e o parallel-rdp, MIT). O APK distribui o
  `libmupen64plus_next_gles3_libretro.so`, compilado sem modificações de <https://github.com/libretro/mupen64plus-libretro-nx> no commit `8623e490a8773fcb6c10f424cebbdb0ac44e88ea`
  (fixado em `build-core.ps1`, com a mesma receita do buildbot do libretro). Quem distribuir o APK
  precisa oferecer o código-fonte correspondente (esse endereço e commit) e
  manter este aviso.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do Mupen64Plus-Next.

## Compilar

É um build grande (submódulos, C++ pesado): roda no CI do GitHub, num job
por core, e o `.so` sai no artefato `core-mupen64plus` do workflow Android. Pra rodar
fora do CI: git, o Android NDK 28.2, CMake e Ninja (ou só o NDK, nos cores
de ndk-build), e PowerShell 7.

```powershell
pwsh -File cores\mupen64plus\build-core.ps1 -Jobs 4
```

```powershell
.\gradlew.bat :cores:mupen64plus:installDebug
```
