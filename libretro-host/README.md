# libretro-host

Biblioteca Android (MIT) que transforma qualquer core [libretro](https://www.libretro.com)
num plugin do AnyConsole. O trabalho fica no adaptador nativo
[`runtime/retro`](../runtime/retro) (Rust); aqui só há a ponte JNI e o
`LibretroCoreService`, que implementa o `ICore`.

Um plugin libretro é:

1. um módulo de app que depende de `:libretro-host`;
2. o `.so` do core em `src/main/jniLibs/arm64-v8a/` (com prefixo `lib`);
3. uma subclasse de `LibretroCoreService` dizendo o nome do `.so`;
4. o serviço declarado no manifesto com a action `com.anyconsole.CORE`.

Exemplo completo: [`cores/mgba`](../cores/mgba).

O que o adaptador cobre hoje: vídeo por software (0RGB1555, RGB565, XRGB8888)
direto na Surface do shell, áudio por AAudio no processo do core (a escrita
bloqueante dita o ritmo da emulação), input pela shared memory do
`anyconsole-ipc` (RetroPad e analógicos), save de bateria em
`files/saves/<core>-<id da ROM>.srm` e save states pelo `ICore`.

Ainda não: opções de core, renderização por hardware (OpenGL/Vulkan), cheats,
mais de um jogo por processo.
