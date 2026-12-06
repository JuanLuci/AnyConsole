# Beetle Saturn (plugin libretro)

Plugin do AnyConsole pra saturn, usando o core libretro do
[Beetle Saturn](https://github.com/libretro/beetle-saturn-libretro) através do [`libretro-host`](../../libretro-host).

Precisa da BIOS do Saturn do usuário (`sega_101.bin` ou `mpr-17933.bin`) na pasta de sistema. Renderiza por software: pesado, pede um aparelho rápido.

**Ainda não rodou num aparelho.** Renderiza por software, pelo mesmo caminho dos outros cores.

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts) é MIT, ver [LICENSE](LICENSE).
- O Beetle Saturn é de seus autores, sob a **GNU General Public License 2.0 ou posterior** (GPL-2.0-or-later). O APK distribui o
  `libmednafen_saturn_libretro.so` sem modificações, o build arm64-v8a do
  [buildbot do libretro](https://buildbot.libretro.com/nightly/android/latest/arm64-v8a/)
  (`mednafen_saturn_libretro_android.so.zip`, SHA-256 `14fb98746d5a3795b0a4ec26410f80d3c21e90680d09b090a00e9b73f9350bb3`), compilado de
  <https://github.com/libretro/beetle-saturn-libretro> no commit `7126d65b83b65b4316736434ecca2f5ff4f1a3dd`
  (o hash está na string de versão do próprio `.so`). Quem distribuir o APK
  precisa oferecer o código-fonte correspondente (esse endereço e commit) e
  manter este aviso.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do Beetle Saturn.

## Montar

O buildbot só guarda o build mais recente. O `build-core.ps1` baixa uma vez
pra `AnyConsole-deps\downloads\buildbot-android\mednafen_saturn` e confere o
SHA-256; se o buildbot já trocou o build e não houver a cópia guardada, ele
para e mostra o commit do build novo, pra atualizar o script e este README.

```powershell
powershell -ExecutionPolicy Bypass -File cores\saturn\build-core.ps1
```

```powershell
.\gradlew.bat :cores:saturn:installDebug
```
