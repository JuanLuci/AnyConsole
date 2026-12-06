# Flycast (plugin libretro)

Plugin do AnyConsole pra dc, usando o core libretro do
[Flycast](https://github.com/flyinghead/flycast) através do [`libretro-host`](../../libretro-host).

Roda sem BIOS (HLE). Com `dc_boot.bin` e `dc_flash.bin` do usuário em `system/dc`, usa a BIOS de verdade.

**Ainda não rodou num aparelho.** Usa o caminho GLES do adaptador (`runtime/retro/src/hw.rs`), que também nunca rodou num aparelho.

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts) é MIT, ver [LICENSE](LICENSE).
- O Flycast é de seus autores, sob a **GNU General Public License 2.0** (GPL-2.0). O APK distribui o
  `libflycast_libretro.so` sem modificações, o build arm64-v8a do
  [buildbot do libretro](https://buildbot.libretro.com/nightly/android/latest/arm64-v8a/)
  (`flycast_libretro_android.so.zip`, SHA-256 `84cd78a52213a5ed66df513687c44cdda7809b02e0f50e5cd466e9fbbedb8fdc`), compilado de
  <https://github.com/flyinghead/flycast> no commit `9f4baa92a4fb9c9390e0e04f786a4a46284847aa`
  (o hash está na string de versão do próprio `.so`). Quem distribuir o APK
  precisa oferecer o código-fonte correspondente (esse endereço e commit) e
  manter este aviso.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do Flycast.

## Montar

O buildbot só guarda o build mais recente. O `build-core.ps1` baixa uma vez
pra `AnyConsole-deps\downloads\buildbot-android\flycast` e confere o
SHA-256; se o buildbot já trocou o build e não houver a cópia guardada, ele
para e mostra o commit do build novo, pra atualizar o script e este README.

```powershell
powershell -ExecutionPolicy Bypass -File cores\flycast\build-core.ps1
```

```powershell
.\gradlew.bat :cores:flycast:installDebug
```
