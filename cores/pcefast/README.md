# Beetle PCE Fast (plugin libretro)

Plugin do AnyConsole pra PC Engine e TurboGrafx-16, usando o core libretro do
[Beetle PCE Fast](https://github.com/libretro/beetle-pce-fast-libretro) através do [`libretro-host`](../../libretro-host).

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts, ROM de teste) é MIT, ver [LICENSE](LICENSE).
- O Beetle PCE Fast é de seus autores, sob a **GNU General Public License 2.0**. O APK distribui o
  `libmednafen_pce_fast_libretro.so` sem modificações, compilado de <https://github.com/libretro/beetle-pce-fast-libretro> no
  commit `2e08e70fdb558ad865b738d48ffab5b03c4716e7` (fixado em `build-core.ps1`). Quem distribuir o
  APK precisa oferecer o código-fonte correspondente (esse endereço e
  commit) e manter este aviso.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do Beetle PCE Fast.

## Compilar

```powershell
powershell -ExecutionPolicy Bypass -File cores\pcefast\build-core.ps1
```

```powershell
.\gradlew.bat :cores:pcefast:installDebug
```

O `.so` vai pra `src/main/jniLibs/arm64-v8a/` e não é versionado.

## BIOS

HuCards rodam sem BIOS. PC Engine CD precisa do System Card (`syscard3.pce`)
extraído do próprio aparelho, na pasta `system` do plugin; o AnyConsole nunca
distribui BIOS. Jogos em CD entram como `.cue` + trilhas (contrato API 3).

## Testado

[`testrom/build.ps1`](testrom/build.ps1) monta uma ROM nossa, escrita à mão
sem assembler, que pinta a tela com uma cor que codifica os botões (a
tabela está no script). [`tools/headless/pixel-check.ps1`](../../tools/headless/pixel-check.ps1)
confere a cor dos frames salvos. Conferido no Windows com o core do
buildbot do libretro (posicional: A do ICore vira II, B vira I, START vira Run, SELECT vira Select); no Android é o caso `pce-input` da suíte
(`tools/headless/suite-android.ps1`), que roda quando o plugin estiver
instalado.
