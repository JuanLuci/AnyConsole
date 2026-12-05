# AnyConsole

Shell que junta emuladores open source (cada um num processo/APK separado) em Android e Windows, com configuração automática por aparelho como diferencial.

- [Contexto e decisões](docs/contexto.md)
- [core-api](core-api): contrato de IPC entre shell e cores (MIT)

## Estrutura

| Módulo | O que é | Licença |
|---|---|---|
| `shell` | App Android (`com.anyconsole`; flavor `github` vira `com.anyconsole.github`) | PolyForm Shield |
| `core-api` | Contrato AIDL entre shell e cores | MIT |
| `cores/testpattern` | Core de referência que não emula nada (`com.anyconsole.core.testpattern`) | MIT |

Os cores de verdade (GPL) não vão neste repositório: cada um fica no próprio fork, que depende do `core-api`.

## Compilar e testar

Requisitos: JDK 17+ e Android SDK 36 (o `local.properties` aponta pro SDK).

```powershell
.\gradlew.bat assembleDebug
```

Instalar no aparelho (depuração USB ligada):

```powershell
.\gradlew.bat :shell:installPlayDebug :cores:testpattern:installDebug
```

Abra o AnyConsole, toque em "AnyConsole Test Pattern" e escolha qualquer arquivo como ROM.

## Licenças

O shell usa a PolyForm Shield (arquivo LICENSE da raiz ainda a adicionar). `core-api` e `cores/testpattern` são MIT.
