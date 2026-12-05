# melonDS (plugin libretro)

Plugin do AnyConsole pra Nintendo DS, usando o core libretro do
[melonDS](https://github.com/libretro/melonDS) através do [`libretro-host`](../../libretro-host).
As duas telas saem empilhadas num frame só (256x384). Sem os arquivos do
console (`bios7.bin`, `bios9.bin`, `firmware.bin` na pasta de sistema), o core
usa a FreeBIOS que vem com ele e inicia o jogo direto.

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts) é MIT, ver [LICENSE](LICENSE).
- O melonDS é de Arisotura e colaboradores, sob a **GNU General Public License 3.0**.
  O APK distribui o `libmelonds_libretro.so` sem modificações, compilado de
  <https://github.com/libretro/melonDS> no commit `4081e8358e66f1ea11879560be6b813dfeaab75a`
  (fixado em `build-core.ps1`). Quem distribuir o APK precisa oferecer o
  código-fonte correspondente (esse endereço e commit) e manter este aviso.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do melonDS.

## Compilar

```powershell
powershell -ExecutionPolicy Bypass -File cores\melonds\build-core.ps1
```

```powershell
.\gradlew.bat :cores:melonds:installDebug
```

O `.so` vai pra `src/main/jniLibs/arm64-v8a/` e não é versionado. Sai com o
renderizador por software e o JIT de ARM64 do próprio melonDS.

## Testado

No Windows, com a DLL do buildbot do libretro: o `argvTest.nds` do
[nds-hb-menu](https://github.com/devkitPro/nds-hb-menu) (GPLv2, release
v0.11.0) inicia pela FreeBIOS e escreve "No arguments!" na tela de baixo.
