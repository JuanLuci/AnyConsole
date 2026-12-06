# LRPS2 (plugin libretro)

Plugin do AnyConsole pra ps2, usando o core libretro do
[LRPS2](https://github.com/libretro/ps2) através do [`libretro-host`](../../libretro-host).

Precisa da BIOS do PS2 do usuário em `pcsx2/bios` na pasta de sistema.

**Ainda não rodou num aparelho.** Usa o caminho GLES do adaptador (`runtime/retro/src/hw.rs`), que também nunca rodou num aparelho.

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts) é MIT, ver [LICENSE](LICENSE).
- O LRPS2 é de seus autores, sob a **GNU General Public License 3.0** (GPL-3.0; o PCSX2 é GPLv3 ou posterior). O APK distribui o
  `libpcsx2_libretro.so` sem modificações, o build arm64-v8a do
  [buildbot do libretro](https://buildbot.libretro.com/nightly/android/latest/arm64-v8a/)
  (`pcsx2_libretro_android.so.zip`, SHA-256 `fe3e0a19893932b39a3ba9d255acab251e72933700da505645bde2ac8fd5be28`), compilado de
  <https://github.com/libretro/ps2> no commit `528014fc3fc4e462856777ba9ea2aa033cf82abc`
  (o hash está na string de versão do próprio `.so`). Quem distribuir o APK
  precisa oferecer o código-fonte correspondente (esse endereço e commit) e
  manter este aviso.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do LRPS2.

## Montar

O buildbot só guarda o build mais recente. O `build-core.ps1` baixa uma vez
pra `AnyConsole-deps\downloads\buildbot-android\pcsx2` e confere o
SHA-256; se o buildbot já trocou o build e não houver a cópia guardada, ele
para e mostra o commit do build novo, pra atualizar o script e este README.

```powershell
powershell -ExecutionPolicy Bypass -File cores\lrps2\build-core.ps1
```

```powershell
.\gradlew.bat :cores:lrps2:installDebug
```
