# Play! (libretro plugin)

AnyConsole plugin for ps2, using the
[Play!](https://github.com/jpd002/Play-) libretro core through [`libretro-host`](../../libretro-host).

Runs some games without a BIOS (IOP HLE). Lighter and less compatible than LRPS2.

It has run on a device (POCO F6 Pro, the PS2 240p Test Suite as `.elf`, ~55 fps), through the adapter's GLES path (`runtime/retro/src/hw.rs`). It needs heap pointer tagging turned off (`libretro-host` manifest): Play! handles the SIGSEGV from protected RAM by comparing addresses, and Android's tag gets in the way.

## Licenses

- The code in this module (Kotlin, manifest, scripts) is MIT, see [LICENSE](LICENSE).
- Play! belongs to its authors, under the **2-clause BSD license** (BSD-2-Clause, text below). The APK ships
  `libplay_libretro.so`, built without modifications from <https://github.com/jpd002/Play-> at commit `1f27232772e484bfb79364b751b84f41f4c87481`
  (pinned in `build-core.ps1`, with the same libretro buildbot recipe). Anyone distributing the APK
  must offer the corresponding source code (that address and commit) and
  keep this notice.
- The core runs in a separate process and talks to the shell only through the AIDL contract; the
  shell is not a derivative work of Play!.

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

## Building

It is a large build (submodules, heavy C++): it runs on GitHub CI, one job
per core, and the `.so` comes out in the `core-play` artifact of the Android workflow. To run it
outside CI: git, Android NDK 28.2, CMake and Ninja (or just the NDK, for the
ndk-build cores), and PowerShell 7.

```powershell
pwsh -File cores\play\build-core.ps1 -Jobs 4
```

```powershell
.\gradlew.bat :cores:play:installDebug
```
