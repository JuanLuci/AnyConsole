# DOSBox Pure (plugin libretro)

Plugin do AnyConsole pra jogos de DOS, usando o core libretro do
[DOSBox Pure](https://github.com/libretro/dosbox-pure) através do [`libretro-host`](../../libretro-host).
Abre o jogo zipado (`.zip`/`.dosz`) ou um `.exe`/`.com`/`.bat` solto. O DOSBox
Pure mapeia o controle pro teclado sozinho em muitos jogos e tem teclado na
tela (L3 por padrão, no RetroPad).

Um `.exe` pode ser de DOS ou de PlayStation: o shell olha o cabeçalho ("MZ"
ou "PS-X EXE") e só oferece o core do console certo
(`CoreMatch.sniff` no Android, `catalog::sniff` no Windows).

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts) é MIT, ver [LICENSE](LICENSE).
- O DOSBox Pure é de Bernhard Schelling e do time do DOSBox, sob a **GNU General
  Public License 2.0 ou posterior**. O APK distribui o `libdosbox_pure_libretro.so`
  sem modificações, compilado de <https://github.com/libretro/dosbox-pure> no commit
  `e39497e7c2a32c67c26e6598dd14f6d58c384bfd` (1.0-preview8, fixado em
  `build-core.ps1`). Quem distribuir o APK precisa oferecer o código-fonte
  correspondente (esse endereço e commit) e manter este aviso.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do DOSBox Pure.

## Compilar

```powershell
powershell -ExecutionPolicy Bypass -File cores\dosbox\build-core.ps1
```

```powershell
.\gradlew.bat :cores:dosbox:installDebug
```

O `.so` vai pra `src/main/jniLibs/arm64-v8a/` e não é versionado.

## Testado

No Windows, com a DLL do buildbot do libretro (mesma versão): um `.COM` nosso
de 21 bytes (modo 13h, enche a tela com a cor 0x28 e fica em loop) sai
vermelho (FF0000) no frame 300. Os bytes estão na tabela de ROMs de
`tools/headless/README.md`.
