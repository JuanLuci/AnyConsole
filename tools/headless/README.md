# Testes sem tela

Rodam jogos de verdade nos cores, sem abrir nada na tela e sem som, e salvam
frames em PNG. Servem pra testar automaticamente (e pra testar sem pegar o
celular de ninguém).

## Android

O build **debug** do shell traz uma instrumentação, `HeadlessRunner`
(`shell/src/debug/.../HeadlessRunner.kt`). Ela faz o papel do shell:
- acha o core pela extensão, como a biblioteca faz;
- conecta no core, liga `anyconsole.audio=off` e `anyconsole.capture=on`;
- põe um `ImageReader` no lugar da tela;
- aplica um roteiro de botões e salva os frames pedidos.

Funciona com o celular bloqueado, e por padrão roda o mais rápido possível
(de 500 a 2000 fps no mGBA num Snapdragon 8 Gen 2).

Pelo PC:

```powershell
powershell -ExecutionPolicy Bypass -File tools\headless\run-android.ps1 -Rom C:\roms\jogo.gba -Frames 600 -Buttons "60:+A,120:-A" -Dump "59,119" -Out jogo
```

Os PNGs vão pra `tools/headless/out/<Out>/`.

- `-Buttons`: roteiro de botões com os nomes do `ICore` (A, B, X, Y, UP, DOWN,
  LEFT, RIGHT, L1, R1, L2, R2, L3, R3, START, SELECT; layout Android, A
  embaixo). Num core libretro, o A do ICore vira o B do RetroPad.
- `-Ref`: compara o último frame com um PNG (tolerância de 8 por canal).
- `-Options "chave=valor|..."`: opções do core.
- `-Throttle`: roda em velocidade real.

Bateria de regressão:

```powershell
powershell -ExecutionPolicy Bypass -File tools\headless\suite-android.ps1
```

`contact-sheet.ps1` junta o último frame de várias saídas numa imagem só.

## ROMs de teste

Nenhuma ROM de terceiros vai pro repositório. A suíte procura em
`..\AnyConsole-deps\roms`:

| Pasta | Origem | Licença |
|---|---|---|
| `gba-tests` | <https://github.com/jsmolka/gba-tests> (os `.gba` da raiz de cada pasta) | MIT |
| `acid2` | `dmg-acid2.gb` e `cgb-acid2.gbc` das releases de <https://github.com/mattcurrie/dmg-acid2> e <https://github.com/mattcurrie/cgb-acid2>, mais `img/reference-dmg.png` / `img/reference.png` (renomeado `reference-cgb.png`) | MIT |
| `ucity` | `ucity.gbc` da release v1.3 de <https://github.com/AntonioND/ucity> | GPL-3.0 |

`refs/gba-tests-passed.png` é a tela "All tests passed" capturada por nós.

Resultados conhecidos com o mGBA (commit `1cf9aba`):
- `arm.gba` e `thumb.gba` falham nos testes 522 e 230 (STM com o registrador base na lista);
- `flash64.gba` falha no teste 001;
- `unsafe.gba` testa comportamento indefinido e falha no 002.

São do core, não do adaptador.
