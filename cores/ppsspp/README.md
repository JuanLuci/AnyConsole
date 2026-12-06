# PPSSPP (plugin libretro)

Plugin do AnyConsole pra psp, usando o core libretro do
[PPSSPP](https://github.com/hrydgard/ppsspp) através do [`libretro-host`](../../libretro-host).

Não precisa de BIOS. Os arquivos de `assets/` do PPSSPP (fontes do flash0, atlas da interface, `compat.ini`) vão no APK e o adaptador copia pra pasta de sistema (`PPSSPP/`) antes do primeiro jogo.

**Ainda não rodou num aparelho.** Usa o caminho GLES do adaptador (`runtime/retro/src/hw.rs`), que também nunca rodou num aparelho.

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts) é MIT, ver [LICENSE](LICENSE).
- O PPSSPP é de seus autores, sob a **GNU General Public License 2.0 ou posterior** (GPL-2.0-or-later). O APK distribui o
  `libppsspp_libretro.so` sem modificações, o build arm64-v8a do
  [buildbot do libretro](https://buildbot.libretro.com/nightly/android/latest/arm64-v8a/)
  (`ppsspp_libretro_android.so.zip`, SHA-256 `87cbc551e516c3dae6aca4fc158fe76760f19bc1a3ca03dec1e667bfdf732f7e`), compilado de
  <https://github.com/hrydgard/ppsspp> no commit `ad7d2994573f1778f20d14fb0f503e4a87c9015d`
  (o hash está na string de versão do próprio `.so`). Quem distribuir o APK
  precisa oferecer o código-fonte correspondente (esse endereço e commit) e
  manter este aviso.
- Os arquivos de dados em `assets/system/` (gerados pelo `build-core.ps1`) são do mesmo projeto, no mesmo commit, sob a mesma licença.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do PPSSPP.

## Montar

O buildbot só guarda o build mais recente. O `build-core.ps1` baixa uma vez
pra `AnyConsole-deps\downloads\buildbot-android\ppsspp` e confere o
SHA-256; se o buildbot já trocou o build e não houver a cópia guardada, ele
para e mostra o commit do build novo, pra atualizar o script e este README.

```powershell
powershell -ExecutionPolicy Bypass -File cores\ppsspp\build-core.ps1
```

```powershell
.\gradlew.bat :cores:ppsspp:installDebug
```
