# bsnes (plugin libretro)

Plugin do AnyConsole pra Super Nintendo, usando o core libretro do
[bsnes](https://github.com/libretro/bsnes) através do
[`libretro-host`](../../libretro-host). O bsnes prioriza precisão; o Snes9x,
mais leve, tem licença não comercial e fica de fora.

## Licenças

- O código deste módulo (Kotlin, manifesto, script) é MIT, ver [LICENSE](LICENSE).
- O bsnes é de byuu e colaboradores, sob a **GNU General Public License 3.0**
  (só a versão 3). Inclui o SameBoy (MIT) pro Super Game Boy. O APK
  distribui o `libbsnes_libretro.so` sem modificações, compilado de
  <https://github.com/libretro/bsnes> no commit
  `63ee22f7af8f5d1ada295c2c98fd7bf261fa62a7` (fixado em `build-core.ps1`).
  Quem distribuir o APK precisa oferecer o código-fonte correspondente (esse
  endereço e commit) e manter este aviso.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do bsnes.

## Compilar

Uns 10 minutos com um job só (`-Jobs 2` se tiver memória sobrando):

```powershell
powershell -ExecutionPolicy Bypass -File cores\bsnes\build-core.ps1
```

```powershell
.\gradlew.bat :cores:bsnes:installDebug
```

O `.so` vai pra `src/main/jniLibs/arm64-v8a/` e não é versionado.

Jogos com chips DSP/Cx4/ST010 rodam por emulação de alto nível; os arquivos
de firmware desses chips nunca vêm com o AnyConsole.

## Testado

Sem tela, pelo `HeadlessRunner` (ver [tools/headless](../../tools/headless)),
com as ROMs de [undisbeliever/snes-test-roms](https://github.com/undisbeliever/snes-test-roms)
(MIT): renderização correta, de 380 a 470 fps sem limite num Snapdragon 8
Gen 2.

Input: [`testrom/build.ps1`](testrom/build.ps1) monta uma ROM nossa de 32 KB
(65816 escrito à mão, sem assembler) que pinta uma faixa branca por botão
apertado; [`tools/headless/snes-input.ps1`](../../tools/headless/snes-input.ps1)
lê os frames e diz quais botões o jogo viu. Conferido no Windows com o bsnes
do buildbot do libretro: o mapeamento é posicional (A do ICore vira B do
SNES, B vira A, X vira Y, Y vira X; L1/R1 viram L/R). É o caso `snes-input`
da suíte do Android.
