# libretro-host

Android library ([MPL 2.0](LICENSE)) that turns any [libretro](https://www.libretro.com) core
into an AnyConsole plugin. The work lives in the native adapter
[`runtime/retro`](../runtime/retro) (Rust); here there is only the JNI bridge and
`LibretroCoreService`, which implements `ICore`.

A libretro plugin is:

1. an app module that depends on `:libretro-host`;
2. the core's `.so` in `src/main/jniLibs/arm64-v8a/` (with the `lib` prefix);
3. a subclass of `LibretroCoreService` giving the name of the `.so`;
4. the service declared in the manifest with the action `com.anyconsole.CORE`.

Full example: [`cores/mgba`](https://github.com/emucore-works/cores/tree/main/cores/mgba)
in the cores repository.

What the adapter covers today: software video (0RGB1555, RGB565, XRGB8888)
straight to the shell's Surface, audio through AAudio in the core's process (the
blocking write sets the emulation pace), input through the `anyconsole-ipc`
shared memory (RetroPad and analog sticks), battery saves in
`files/saves/<core>-<ROM id>.srm` and save states through `ICore`.

Not yet: core options, hardware rendering (OpenGL/Vulkan), cheats,
more than one game per process.
