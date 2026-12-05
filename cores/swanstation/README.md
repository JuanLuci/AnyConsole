# SwanStation (plugin libretro)

Plugin do AnyConsole pra PlayStation, usando o core libretro do
[SwanStation](https://github.com/libretro/swanstation) através do [`libretro-host`](../../libretro-host).
O PCSX ReARMed também abre jogos de PS1 e tem BIOS própria (HLE); o
SwanStation é mais preciso, mas precisa da BIOS do console (`scph5501.bin` e
afins, que o usuário fornece na pasta de sistema) pra jogos em disco.
Executáveis (`.exe` do PSn00bSDK e afins) abrem sem BIOS.

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts) é MIT, ver [LICENSE](LICENSE).
- O SwanStation (fork do DuckStation da época em que era GPL) é de seus autores,
  sob a **GNU General Public License 3.0**. O APK distribui o
  `libswanstation_libretro.so` sem modificações, compilado de
  <https://github.com/libretro/swanstation> no commit
  `631f0fb31b809e0f889d7c551fe695788e39c1d3` (fixado em `build-core.ps1`). Quem
  distribuir o APK precisa oferecer o código-fonte correspondente (esse endereço
  e commit) e manter este aviso.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do SwanStation.

## Opções

No Android o plugin liga o core com `swanstation_GPU_Renderer=Software`
(`defaultOptions`): o caminho GLES do adaptador ainda não rodou num aparelho.
No Windows ele usa OpenGL (o primeiro core de verdade a rodar pelo nosso
caminho de renderização por hardware).

## Compilar

Requisitos: git, o Android NDK, CMake (o script usa o de
`AnyConsole-deps\downloads\cmake` se não houver um no PATH) e Ninja (acha o
do Visual Studio Build Tools).

```powershell
powershell -ExecutionPolicy Bypass -File cores\swanstation\build-core.ps1
```

```powershell
.\gradlew.bat :cores:swanstation:installDebug
```

O `.so` vai pra `src/main/jniLibs/arm64-v8a/` e não é versionado. Sai sem LTO
(o link com LTO não cabe na memória da máquina de desenvolvimento).

## Testado

No Windows, com a DLL do buildbot do libretro (mesmo commit), sem BIOS: os
exemplos `hello`, `balls` e `n00bdemo` do PSn00bSDK rodam com OpenGL e com o
renderizador por software. Fechar a sessão com OpenGL derrubava o processo do
core até o adaptador passar a chamar o `context_destroy` antes do
`retro_unload_game`, como o RetroArch.
