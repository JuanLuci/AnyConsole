# Yaba Sanshiro (plugin libretro)

Plugin do AnyConsole pra saturn, usando o core libretro do
[Yaba Sanshiro 2](https://github.com/libretro/yabause/tree/yabasanshiro) através do [`libretro-host`](../../libretro-host).

Feito pensando no Android: tem dynarec ARM64 do SH-2 (o do devMiyax) e
renderiza em GLES3, pelo caminho de hardware do adaptador
(`runtime/retro/src/hw.rs`). É a alternativa ao Beetle Saturn
([`cores/saturn`](../saturn)), que não tem dynarec e é pesado demais no celular.

Precisa da BIOS do Saturn do usuário (`sega_101.bin`, `mpr-17933.bin` ou
`saturn_bios.bin`) na pasta de sistema: o core se recusa a abrir sem ela (a BIOS
emulada dele é só pra depuração).

**Ainda não rodou num aparelho.**

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts) é MIT, ver [LICENSE](LICENSE).
- O Yaba Sanshiro (Yabause) é de seus autores, sob a **GNU General Public License 2.0 ou posterior** (GPL-2.0-or-later). O APK distribui o
  `libyabasanshiro_libretro.so`, compilado sem modificações de <https://github.com/libretro/yabause> (branch `yabasanshiro`) no commit `10f50efbbfed745757ce20d34ced7c80f06c68dd`
  (fixado em `build-core.ps1`, com a mesma receita do buildbot do libretro). Quem distribuir o APK
  precisa oferecer o código-fonte correspondente (esse endereço e commit) e
  manter este aviso.
- O repositório traz também um `EULA.txt` do devMiyax, que vale pros binários
  que ele distribui (o app Yaba Sanshiro); este plugin é compilado do
  código-fonte sob a GPL, que não admite restrições extras.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do Yaba Sanshiro.

## Compilar

Roda no CI do GitHub, num job por core, e o `.so` sai no artefato
`core-yabasanshiro` do workflow Android. Pra rodar fora do CI: git, o Android
NDK 28.2 e PowerShell 7.

```powershell
pwsh -File cores\yabasanshiro\build-core.ps1 -Jobs 4
```
