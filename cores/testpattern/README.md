# Test Pattern (reference core)

A core that emulates nothing. It is there to test the shell → core path (discovery, bind, ROM, Surface, input, save state) without depending on any emulator, and as an example for anyone porting a real core.

MIT license (see [LICENSE](LICENSE)), same as `core-api`, so the code can be copied into GPL cores.

What shows up on screen:
- color bars and a line that sweeps the screen (if the line stutters, a frame was dropped);
- frame number and Surface resolution;
- size in bytes of the file chosen as the ROM;
- the analog stick and the 16 buttons, lit when pressed.
