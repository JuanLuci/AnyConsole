# SameBoy (plugin libretro)

Plugin do AnyConsole pra Game Boy e Game Boy Color, usando o core libretro do
[SameBoy](https://github.com/LIJI32/SameBoy) através do [`libretro-host`](../../libretro-host).
É o core mais preciso de GB/GBC que temos; o mGBA também abre `.gb` e `.gbc`,
e o usuário escolhe qual usar nos detalhes do jogo.

## Licenças

- O código deste módulo (Kotlin, manifesto, scripts) é MIT, ver [LICENSE](LICENSE).
- O SameBoy é de Lior Halphon e colaboradores, sob a **Expat License (MIT)**, inclusive
  as boot ROMs próprias dele (`BootROMs/prebuilt`), que vão embutidas no core: nenhuma
  boot ROM da Nintendo é usada. O APK distribui o `libsameboy_libretro.so` sem
  modificações, compilado de <https://github.com/LIJI32/SameBoy> no commit
  `90e2899574b7b63c59dce8a7276783426d52a068` (v1.0.5, ramo libretro), fixado em
  `build-core.ps1`. Manter este aviso e o da licença do SameBoy.
- O core roda em outro processo e fala com o shell só pelo contrato AIDL.

## Compilar

```powershell
powershell -ExecutionPolicy Bypass -File cores\sameboy\build-core.ps1
```

```powershell
.\gradlew.bat :cores:sameboy:installDebug
```

O `.so` vai pra `src/main/jniLibs/arm64-v8a/` e não é versionado. O Makefile do
SameBoy transforma as boot ROMs em C com `hexdump`, que o Windows não tem; o
script gera esses arquivos antes do `ndk-build`.

## Testado

No Windows, com a DLL do buildbot do libretro (mesmo commit): `dmg-acid2` e
`cgb-acid2` batem pixel a pixel com as referências (mesmas cores nas mesmas
posições) no frame 500. No Android, os casos `sameboy-acid2-dmg` e
`sameboy-acid2-cgb` da suíte (`tools/headless/suite-android.ps1`) rodam quando
o plugin estiver instalado.
