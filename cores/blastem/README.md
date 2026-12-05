# BlastEm (plugin libretro)

Plugin do AnyConsole pra Mega Drive / Genesis, usando o core libretro do
[BlastEm](https://www.retrodev.com/blastem/) através do [`libretro-host`](../../libretro-host).

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts, ROM de teste) é MIT, ver [LICENSE](LICENSE).
- O BlastEm é de Michael Pavone e colaboradores, sob a **GNU General Public License 3.0**. O APK
  distribui o `libblastem_libretro.so` sem modificações, compilado de
  <https://github.com/libretro/blastem> no commit `1935a96634f89ff43ee43bcdbeb1d7257c70afdb`
  (fixado em `build-core.ps1`). Quem distribuir o APK precisa oferecer o código-fonte
  correspondente (esse endereço e commit) e manter este aviso.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do BlastEm.

Escolhido no lugar do Genesis Plus GX e do PicoDrive, que têm licença não comercial.

## Compilar

Precisa de Python 3 (gera os cores de 68000 e Z80 em C; o JIT do BlastEm é só x86).

```powershell
powershell -ExecutionPolicy Bypass -File cores\blastem\build-core.ps1
```

```powershell
.\gradlew.bat :cores:blastem:installDebug
```

O `.so` vai pra `src/main/jniLibs/arm64-v8a/` e não é versionado.

## Controle

O BlastEm põe A, B e C do Mega Drive no B, A e R do RetroPad. No ICore (layout
Android): **A → A, B → B, R1 → C**, X e Y viram o Y e o X do controle de 6
botões, L1 o Z e SELECT o Mode.

## Testado

[`testrom/build.ps1`](testrom/build.ps1) monta uma ROM nossa (68000, escrita à
mão sem assembler) que pinta o fundo com uma cor que codifica o controle de 3
botões (a tabela está no script). Conferido no Windows com o core do buildbot
do libretro e [`tools/headless/pixel-check.ps1`](../../tools/headless/pixel-check.ps1);
no Android é o caso `md-input` da suíte (`tools/headless/suite-android.ps1`),
que roda quando o plugin estiver instalado.
