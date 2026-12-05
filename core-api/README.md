# core-api

Contrato de IPC entre o shell e os cores. **Licença MIT** (ver [LICENSE](LICENSE)), ao contrário do resto do repositório.

Por que separado: este código é compilado dentro dos cores, que são GPL. A PolyForm Shield não é compatível com a GPL, então se o contrato estivesse sob Shield nenhum core poderia incluí-lo. MIT é compatível com qualquer GPL.

Regras:
- Só entra aqui o contrato: interfaces AIDL, parcelables, constantes (action `com.anyconsole.CORE`, chaves de metadados do manifest) e, depois, a definição do protocolo de pipes do Windows.
- Nenhuma lógica do shell (configuração automática, perfis, sync) entra aqui.
- Nenhum código GPL entra aqui.
- Compatibilidade binária: métodos novos só no fim do `ICore.aidl`, subindo `API_VERSION`. Nunca reordenar nem remover.

## Como um core implementa

No manifest do core:

```xml
<service
    android:name=".MeuCoreService"
    android:exported="true">
    <intent-filter>
        <action android:name="com.anyconsole.CORE" />
    </intent-filter>
    <meta-data android:name="com.anyconsole.core.CONSOLE" android:value="ps2" />
    <meta-data android:name="com.anyconsole.core.EXTENSIONS" android:value="iso,chd,bin" />
</service>
```

O `onBind()` devolve uma implementação de `ICore.Stub`. Exemplo completo em [cores/testpattern](../cores/testpattern).

