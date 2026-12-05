# FCEUmm (plugin libretro)

Plugin do AnyConsole pra NES e Famicom (incluindo Famicom Disk System), usando
o core libretro do [FCEUmm](https://github.com/libretro/libretro-fceumm)
através do [`libretro-host`](../../libretro-host).

## Licenças

- O código deste módulo (Kotlin, manifesto, script) é MIT, ver [LICENSE](LICENSE).
- O FCEUmm (derivado do FCE Ultra) é de seus autores, sob a **GNU General
  Public License 2.0** (ou posterior). O APK distribui o
  `libfceumm_libretro.so` sem modificações, compilado de
  <https://github.com/libretro/libretro-fceumm> no commit
  `fb919fb6fa881aaa6279b765d480220579e5c606` (fixado em `build-core.ps1`).
  Quem distribuir o APK precisa oferecer o código-fonte correspondente (esse
  endereço e commit) e manter este aviso.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do FCEUmm.

## Compilar

```powershell
powershell -ExecutionPolicy Bypass -File cores\fceumm\build-core.ps1
```

```powershell
.\gradlew.bat :cores:fceumm:installDebug
```

O `.so` vai pra `src/main/jniLibs/arm64-v8a/` e não é versionado.

Jogos de Famicom Disk System (`.fds`) precisam da BIOS `disksys.rom`, que o
AnyConsole nunca distribui: quem quiser coloca o arquivo extraído do próprio
console na pasta `system` do plugin. Cartuchos (`.nes`, `.unf`) não precisam
de nada.

## Testado

Sem tela, pelo `HeadlessRunner` (ver [tools/headless](../../tools/headless)):

- [AccuracyCoin](https://github.com/100thCoin/AccuracyCoin) (MIT): roda as 22
  páginas; o FCEUmm passa em 84 de 147 testes (limite de precisão do core).
- [Nova the Squirrel](https://github.com/NovaSquirrel/NovaTheSquirrel) (GPL-3):
  título, seleção de fase, input.
- [240p Test Suite](https://github.com/pinobatch/240p-test-mini) (GPL-2): menu e input.
