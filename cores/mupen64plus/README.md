# Mupen64Plus-Next (plugin libretro)

Plugin do AnyConsole pra n64, usando o core libretro do
[Mupen64Plus-Next](https://github.com/libretro/mupen64plus-libretro-nx) através do [`libretro-host`](../../libretro-host).

Não precisa de BIOS. Build `gles3` do buildbot (GLideN64 em GLES 3).

**Ainda não rodou num aparelho.** Usa o caminho GLES do adaptador (`runtime/retro/src/hw.rs`), que também nunca rodou num aparelho.

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts) é MIT, ver [LICENSE](LICENSE).
- O Mupen64Plus-Next é de seus autores, sob a **GNU General Public License 2.0** (GPL-2.0; partes, como o GLideN64, também GPLv2, e o parallel-rdp, MIT). O APK distribui o
  `libmupen64plus_next_gles3_libretro.so` sem modificações, o build arm64-v8a do
  [buildbot do libretro](https://buildbot.libretro.com/nightly/android/latest/arm64-v8a/)
  (`mupen64plus_next_gles3_libretro_android.so.zip`, SHA-256 `9ea1a1fcb11b18342c150e28a558c4b61d9eeae7b903f2a2cd3ef20c163d0dfe`), compilado de
  <https://github.com/libretro/mupen64plus-libretro-nx> no commit `8623e490a8773fcb6c10f424cebbdb0ac44e88ea`
  (o hash está na string de versão do próprio `.so`). Quem distribuir o APK
  precisa oferecer o código-fonte correspondente (esse endereço e commit) e
  manter este aviso.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do Mupen64Plus-Next.

## Montar

O buildbot só guarda o build mais recente. O `build-core.ps1` baixa uma vez
pra `AnyConsole-deps\downloads\buildbot-android\mupen64plus_next_gles3` e confere o
SHA-256; se o buildbot já trocou o build e não houver a cópia guardada, ele
para e mostra o commit do build novo, pra atualizar o script e este README.

```powershell
powershell -ExecutionPolicy Bypass -File cores\mupen64plus\build-core.ps1
```

```powershell
.\gradlew.bat :cores:mupen64plus:installDebug
```
