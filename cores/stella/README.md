# Stella (plugin libretro)

Plugin do AnyConsole pra Atari 2600, usando o core libretro do
[Stella](https://github.com/stella-emu/stella) através do [`libretro-host`](../../libretro-host).

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts, ROM de teste) é MIT, ver [LICENSE](LICENSE).
- O Stella é de seus autores, sob a **GNU General Public License 2.0**. O APK distribui o
  `libstella_libretro.so` sem modificações, compilado de <https://github.com/stella-emu/stella> no
  commit `d55b1aec0d067a4c901a6dcdf81cb8f579685659` (versão 7.0) (fixado em `build-core.ps1`). Quem distribuir o
  APK precisa oferecer o código-fonte correspondente (esse endereço e
  commit) e manter este aviso.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do Stella.

## Compilar

```powershell
powershell -ExecutionPolicy Bypass -File cores\stella\build-core.ps1
```

```powershell
.\gradlew.bat :cores:stella:installDebug
```

O `.so` vai pra `src/main/jniLibs/arm64-v8a/` e não é versionado.

Compila com um job só por padrão (o código é grande e a máquina de
desenvolvimento tem pouca memória); passe `-Jobs 2` se tiver sobrando.

## Testado

[`testrom/build.ps1`](testrom/build.ps1) monta uma ROM nossa, escrita à mão
sem assembler, que pinta a tela com uma cor que codifica os botões (a
tabela está no script). [`tools/headless/pixel-check.ps1`](../../tools/headless/pixel-check.ps1)
confere a cor dos frames salvos. Conferido no Windows com o core do
buildbot do libretro (A do ICore vira o botão do joystick); no Android é o caso `a26-input` da suíte
(`tools/headless/suite-android.ps1`), que roda quando o plugin estiver
instalado.
