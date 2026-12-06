# Dolphin (plugin libretro)

Plugin do AnyConsole pra gc, wii, usando o core libretro do
[Dolphin](https://github.com/libretro/dolphin) através do [`libretro-host`](../../libretro-host).

Não precisa de BIOS. A pasta `Data/Sys` do Dolphin (configurações por jogo, shaders, fontes) vai no APK e o adaptador copia pra `dolphin-emu/Sys` na pasta de sistema antes do primeiro jogo. Dois serviços no mesmo APK, GameCube e Wii, pra biblioteca separar os consoles; um `.iso` vai pra um ou outro pelo conteúdo.

**Ainda não rodou num aparelho.** Usa o caminho GLES do adaptador (`runtime/retro/src/hw.rs`), que também nunca rodou num aparelho.

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts) é MIT, ver [LICENSE](LICENSE).
- O Dolphin é de seus autores, sob a **GNU General Public License 2.0 ou posterior** na maior parte do código; o conjunto, segundo o próprio projeto, é compatível com a **GPLv3**, que é a licença do binário. O APK distribui o
  `libdolphin_libretro.so` sem modificações, o build arm64-v8a do
  [buildbot do libretro](https://buildbot.libretro.com/nightly/android/latest/arm64-v8a/)
  (`dolphin_libretro_android.so.zip`, SHA-256 `5ddca9c99610ac80ab16dca8f2e2276c4ec4d656d37fe90c7f18e0000a7f82cc`), compilado de
  <https://github.com/libretro/dolphin> no commit `ef51acdf9160f57da0222c2f9a705b685b5690a5`
  (o hash está na string de versão do próprio `.so`). Quem distribuir o APK
  precisa oferecer o código-fonte correspondente (esse endereço e commit) e
  manter este aviso.
- Os arquivos de dados em `assets/system/` (gerados pelo `build-core.ps1`) são do mesmo projeto, no mesmo commit, sob a mesma licença.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do Dolphin.

## Montar

O buildbot só guarda o build mais recente. O `build-core.ps1` baixa uma vez
pra `AnyConsole-deps\downloads\buildbot-android\dolphin` e confere o
SHA-256; se o buildbot já trocou o build e não houver a cópia guardada, ele
para e mostra o commit do build novo, pra atualizar o script e este README.

```powershell
powershell -ExecutionPolicy Bypass -File cores\dolphin\build-core.ps1
```

```powershell
.\gradlew.bat :cores:dolphin:installDebug
```
