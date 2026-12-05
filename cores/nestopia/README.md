# Nestopia UE (plugin libretro)

Plugin do AnyConsole pra NES e Famicom Disk System, usando o core libretro do
[Nestopia UE](https://github.com/libretro/nestopia) através do [`libretro-host`](../../libretro-host).
O FCEUmm também abre `.nes`; o usuário escolhe qual usar nos detalhes do jogo.

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts) é MIT, ver [LICENSE](LICENSE).
- O Nestopia UE é de seus autores, sob a **GNU General Public License 2.0 ou posterior**.
  O APK distribui o `libnestopia_libretro.so` sem modificações, compilado de
  <https://github.com/libretro/nestopia> no commit `d613c2c38f6d30aea69394f62d26a45a8a0932dc`
  (fixado em `build-core.ps1`). Quem distribuir o APK precisa oferecer o
  código-fonte correspondente (esse endereço e commit) e manter este aviso.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL; o
  shell não é obra derivada do Nestopia.

## Opções

O plugin liga o core com `nestopia_blargg_ntsc_filter=disabled`
(`defaultOptions`): o padrão do core é o filtro NTSC "composite", que sai com
602 de largura, borra os pixels e pesa no celular. O shell pode mandar outro
valor com `setOption`.

## Compilar

```powershell
powershell -ExecutionPolicy Bypass -File cores\nestopia\build-core.ps1
```

```powershell
.\gradlew.bat :cores:nestopia:installDebug
```

O `.so` vai pra `src/main/jniLibs/arm64-v8a/` e não é versionado.

## Testado

No Windows, com a DLL do buildbot do libretro (mesmo commit): a 240p Test
Suite abre, e com a opção acima o frame sai em 256x224
(`cargo test -- --ignored catalog_options` no `windows/shell`).
