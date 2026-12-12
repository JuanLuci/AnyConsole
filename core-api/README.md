# core-api

IPC contract between the shell and the cores. **MIT license** (see [LICENSE](LICENSE)), unlike the apps (PolyForm Shield) and the libretro adapter (MPL 2.0).

Why it is separate: this code is compiled into the cores, which are GPL. PolyForm Shield is not compatible with the GPL, so if the contract were under Shield no core could include it. MIT is compatible with any GPL.

Rules:
- Only the contract goes here: AIDL interfaces, parcelables, constants (action `com.anyconsole.CORE`, manifest metadata keys), the input channel (`InputChannel`, `include/anyconsole_ipc.h` and the Rust lib in `runtime/ipc`) and, later, the definition of the Windows pipe protocol.
- No shell logic (automatic configuration, profiles, sync) goes here.
- No GPL code goes here.
- Binary compatibility: new methods only at the end of `ICore.aidl`, bumping `API_VERSION`. Never reorder or remove.

## How a core implements it

In the core's manifest:

```xml
<service
    android:name=".MyCoreService"
    android:exported="true">
    <intent-filter>
        <action android:name="com.anyconsole.CORE" />
    </intent-filter>
    <meta-data android:name="com.anyconsole.core.CONSOLE" android:value="ps2" />
    <meta-data android:name="com.anyconsole.core.EXTENSIONS" android:value="iso,chd,bin" />
</service>
```

`onBind()` returns an implementation of `ICore.Stub`. Full example in [cores/testpattern](../cores/testpattern).

## Input

The controller does not arrive through AIDL calls. The shell hands over a shared memory region in `setInputChannel()` and writes to it on every event; the core reads it **once per frame**, at the point where the emulator polls the controller.

Kotlin:

```kotlin
override fun setInputChannel(channel: ParcelFileDescriptor?) {
    channel?.use { input = InputChannel.open(it) }
}

// in the emulation loop, once per frame:
if (input.poll(0)) {
    val pressed = input.buttons            // ICore.BUTTON_* mask
    val lx = input.axis(InputChannel.AXIS_LX)
}
```

C/C++ (`include/anyconsole_ipc.h`, linking `libanyconsole_ipc.so`, which already ships in the AAR):

```c
AciChannel* ch = aci_input_open(fd);   // in setInputChannel; then close the fd
AciPadState s;
if (aci_input_poll(ch, 0, &s)) { /* s.buttons, s.axes[ACI_AXIS_LX] */ }
aci_input_close(ch);                   // when unloading the game
```

The region is read-only in the core, and every read is consistent: it never returns a half-written state.

