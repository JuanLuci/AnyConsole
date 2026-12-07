# Play! (plugin libretro)

Plugin do AnyConsole pra ps2, usando o core libretro do
[Play!](https://github.com/jpd002/Play-) através do [`libretro-host`](../../libretro-host).

Roda parte dos jogos sem BIOS (HLE do IOP). Mais leve e menos compatível que o LRPS2.

Rodou num aparelho (POCO F6 Pro, 240p Test Suite de PS2 em `.elf`, ~55 fps), pelo caminho GLES do adaptador (`runtime/retro/src/hw.rs`). Precisa da marcação de ponteiros do heap desligada (manifesto do `libretro-host`): o Play! trata o SIGSEGV da RAM protegida comparando endereços, e a marca do Android atrapalha.

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts) é MIT, ver [LICENSE](LICENSE).
- O Play! é de seus autores, sob a **licença BSD de 2 cláusulas** (BSD-2-Clause, texto abaixo). O APK distribui o
  `libplay_libretro.so`, compilado sem modificações de <https://github.com/jpd002/Play-> no commit `1f27232772e484bfb79364b751b84f41f4c87481`
  (fixado em `build-core.ps1`, com a mesma receita do buildbot do libretro). Quem distribuir o APK
  precisa oferecer o código-fonte correspondente (esse endereço e commit) e
  manter este aviso.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do Play!.

```
Copyright (c) 2006-2026, Jean-Philip Desjardins
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

 * Redistributions of source code must retain the above copyright notice,
   this list of conditions and the following disclaimer.
 * Redistributions in binary form must reproduce the above copyright
   notice, this list of conditions and the following disclaimer in the
   documentation and/or other materials provided with the distribution.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE
LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
POSSIBILITY OF SUCH DAMAGE.
```

## Compilar

É um build grande (submódulos, C++ pesado): roda no CI do GitHub, num job
por core, e o `.so` sai no artefato `core-play` do workflow Android. Pra rodar
fora do CI: git, o Android NDK 28.2, CMake e Ninja (ou só o NDK, nos cores
de ndk-build), e PowerShell 7.

```powershell
pwsh -File cores\play\build-core.ps1 -Jobs 4
```

```powershell
.\gradlew.bat :cores:play:installDebug
```
