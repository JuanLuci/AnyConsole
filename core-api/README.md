# core-api

Contrato de IPC entre o shell e os cores. **Licença MIT** (ver [LICENSE](LICENSE)), ao contrário do resto do repositório.

Por que separado: este código é compilado dentro dos cores, que são GPL. A PolyForm Shield não é compatível com a GPL, então se o contrato estivesse sob Shield nenhum core poderia incluí-lo. MIT é compatível com qualquer GPL.

Regras:
- Só entra aqui o contrato: interfaces AIDL, parcelables, constantes (action `com.anyconsole.CORE`, chaves de metadados do manifest), o canal de input (`InputChannel`, `include/anyconsole_ipc.h` e a lib Rust de `runtime/ipc`) e, depois, a definição do protocolo de pipes do Windows.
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

## Input

O controle não chega por chamada AIDL. O shell entrega uma região de shared memory em `setInputChannel()` e escreve nela a cada evento; o core lê **uma vez por frame**, no ponto em que o emulador consulta o controle.

Kotlin:

```kotlin
override fun setInputChannel(channel: ParcelFileDescriptor?) {
    channel?.use { input = InputChannel.open(it) }
}

// no loop de emulação, uma vez por frame:
if (input.poll(0)) {
    val pressed = input.buttons            // máscara ICore.BUTTON_*
    val lx = input.axis(InputChannel.AXIS_LX)
}
```

C/C++ (`include/anyconsole_ipc.h`, linkando `libanyconsole_ipc.so`, que já vem no AAR):

```c
AciChannel* ch = aci_input_open(fd);   // no setInputChannel; depois feche o fd
AciPadState s;
if (aci_input_poll(ch, 0, &s)) { /* s.buttons, s.axes[ACI_AXIS_LX] */ }
aci_input_close(ch);                   // ao descarregar o jogo
```

A região é somente leitura no core, e cada leitura é consistente: nunca devolve um estado escrito pela metade.

