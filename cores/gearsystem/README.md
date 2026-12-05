# Gearsystem (plugin libretro)

Plugin do AnyConsole pra Master System, Game Gear e SG-1000, usando o core libretro do
[Gearsystem](https://github.com/drhelius/Gearsystem) através do [`libretro-host`](../../libretro-host).

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts, ROM de teste) é MIT, ver [LICENSE](LICENSE).
- O Gearsystem é de seus autores, sob a **GNU General Public License 3.0**. O APK distribui o
  `libgearsystem_libretro.so` sem modificações, compilado de <https://github.com/drhelius/Gearsystem> no
  commit `7babc530c30b5bfd06f300a899e44074f8cadcbc` (versão 3.9.27) (fixado em `build-core.ps1`). Quem distribuir o
  APK precisa oferecer o código-fonte correspondente (esse endereço e
  commit) e manter este aviso.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do Gearsystem.

## Compilar

```powershell
powershell -ExecutionPolicy Bypass -File cores\gearsystem\build-core.ps1
```

```powershell
.\gradlew.bat :cores:gearsystem:installDebug
```

O `.so` vai pra `src/main/jniLibs/arm64-v8a/` e não é versionado.

## Testado

[`testrom/build.ps1`](testrom/build.ps1) monta uma ROM nossa, escrita à mão
sem assembler, que pinta a tela com uma cor que codifica os botões (a
tabela está no script). [`tools/headless/pixel-check.ps1`](../../tools/headless/pixel-check.ps1)
confere a cor dos frames salvos. Conferido no Windows com o core do
buildbot do libretro (posicional: A do ICore vira o botão 1, B o botão 2); no Android é o caso `sms-input` da suíte
(`tools/headless/suite-android.ps1`), que roda quando o plugin estiver
instalado.
