# MAME (plugin libretro)

Plugin do AnyConsole pra arcade, usando o core libretro do
[MAME](https://github.com/libretro/mame) através do [`libretro-host`](../../libretro-host).

O jogo é o romset inteiro (`.zip` ou `.7z`, com o nome que o MAME espera, ex.:
`sf2.zip`): o shell não extrai compactado de arcade quando este core está
instalado (`Importer.keepsWhole`). Romsets só de BIOS de placa (`neogeo.zip`,
`pgm.zip`, `naomi.zip`...) são instalados em `mame/bios` na pasta de sistema,
onde o core procura, além da pasta do jogo. Os romsets precisam bater com a
versão do MAME do commit abaixo.

Renderiza por software (o build Android do MAME é sem OpenGL) e usa o
recompilador ARM64 do próprio MAME nas CPUs que têm DRC.

**Ainda não rodou num aparelho.**

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts) é MIT, ver [LICENSE](LICENSE).
- O MAME é de seus autores, sob a **GNU General Public License 2.0 ou posterior** (GPL-2.0-or-later; partes BSD-3-Clause). O APK distribui o
  `libmame_libretro.so`, compilado sem modificações de <https://github.com/libretro/mame> no commit `cbcc82810e126c0fdb6fbae4ecef66bf71ff3dde`
  (fixado em `build-core.ps1`, com a receita do buildbot do libretro). Quem distribuir o APK
  precisa oferecer o código-fonte correspondente (esse endereço e commit) e
  manter este aviso.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do MAME.

## Compilar

É o maior build de todos (horas, GENie + make): roda no CI do GitHub, no
Linux, e o `.so` sai no artefato `core-mame` do workflow Android. Fora do CI:
Linux, git, make, Python 3, o Android NDK 28.2 e PowerShell 7.

```powershell
pwsh -File cores/mame/build-core.ps1 -Jobs 4
```
