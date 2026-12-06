# Play! (plugin libretro)

Plugin do AnyConsole pra ps2, usando o core libretro do
[Play!](https://github.com/jpd002/Play-) através do [`libretro-host`](../../libretro-host).

Roda parte dos jogos sem BIOS (HLE do IOP). Mais leve e menos compatível que o LRPS2.

**Ainda não rodou num aparelho.** Usa o caminho GLES do adaptador (`runtime/retro/src/hw.rs`), que também nunca rodou num aparelho.

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts) é MIT, ver [LICENSE](LICENSE).
- O Play! é de seus autores, sob a **licença BSD de 2 cláusulas** (BSD-2-Clause, texto abaixo). O APK distribui o
  `libplay_libretro.so` sem modificações, o build arm64-v8a do
  [buildbot do libretro](https://buildbot.libretro.com/nightly/android/latest/arm64-v8a/)
  (`play_libretro_android.so.zip`, SHA-256 `821b76232a7773adf6cefad6844a02d1750da485ed7d35f0d367ec933563b714`), compilado de
  <https://github.com/jpd002/Play-> no commit `1f27232772e484bfb79364b751b84f41f4c87481`
  (o hash está na string de versão do próprio `.so`). Quem distribuir o APK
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

## Montar

O buildbot só guarda o build mais recente. O `build-core.ps1` baixa uma vez
pra `AnyConsole-deps\downloads\buildbot-android\play` e confere o
SHA-256; se o buildbot já trocou o build e não houver a cópia guardada, ele
para e mostra o commit do build novo, pra atualizar o script e este README.

```powershell
powershell -ExecutionPolicy Bypass -File cores\play\build-core.ps1
```

```powershell
.\gradlew.bat :cores:play:installDebug
```
