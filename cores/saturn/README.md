# Beetle Saturn (plugin libretro)

Plugin do AnyConsole pra saturn, usando o core libretro do
[Beetle Saturn](https://github.com/libretro/beetle-saturn-libretro) através do [`libretro-host`](../../libretro-host).

Precisa da BIOS do Saturn do usuário (`sega_101.bin` ou `mpr-17933.bin`) na pasta de sistema. Renderiza por software: pesado, pede um aparelho rápido.

**Ainda não rodou num aparelho.** Renderiza por software, pelo mesmo caminho dos outros cores.

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts) é MIT, ver [LICENSE](LICENSE).
- O Beetle Saturn é de seus autores, sob a **GNU General Public License 2.0 ou posterior** (GPL-2.0-or-later). O APK distribui o
  `libmednafen_saturn_libretro.so`, compilado sem modificações de <https://github.com/libretro/beetle-saturn-libretro> no commit `7126d65b83b65b4316736434ecca2f5ff4f1a3dd`
  (fixado em `build-core.ps1`, com a mesma receita do buildbot do libretro). Quem distribuir o APK
  precisa oferecer o código-fonte correspondente (esse endereço e commit) e
  manter este aviso.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do Beetle Saturn.

## Compilar

É um build grande (submódulos, C++ pesado): roda no CI do GitHub, num job
por core, e o `.so` sai no artefato `core-saturn` do workflow Android. Pra rodar
fora do CI: git, o Android NDK 28.2, CMake e Ninja (ou só o NDK, nos cores
de ndk-build), e PowerShell 7.

```powershell
pwsh -File cores\saturn\build-core.ps1 -Jobs 4
```

```powershell
.\gradlew.bat :cores:saturn:installDebug
```
