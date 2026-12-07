# Beetle VB (plugin libretro)

Plugin do AnyConsole pra Virtual Boy, usando o core libretro do
[Beetle VB](https://github.com/libretro/beetle-vb-libretro) através do [`libretro-host`](../../libretro-host).

O 3D do Virtual Boy sai como anáglifo (vermelho e azul) ou lado a lado, nas opções do core.

**Ainda não rodou num aparelho.**

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts) é MIT, ver [LICENSE](LICENSE).
- O Beetle VB é de seus autores, sob a **GNU General Public License 2.0** (GPL-2.0). O APK distribui o
  `libmednafen_vb_libretro.so`, compilado sem modificações de <https://github.com/libretro/beetle-vb-libretro> no commit `3d8052cfee21bf3987545edc684c37f150155d4f`
  (fixado em `build-core.ps1`, com a receita do buildbot do libretro). Quem distribuir o APK
  precisa oferecer o código-fonte correspondente (esse endereço e commit) e
  manter este aviso.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do Beetle VB.

## Compilar

Roda no CI do GitHub (o `.so` sai no artefato `core-vb` do workflow
Android) ou no PC, com git, o Android NDK 28.2 e PowerShell 7.

```powershell
pwsh -File cores/vb/build-core.ps1 -Jobs 4
```
