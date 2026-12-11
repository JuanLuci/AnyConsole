// SPDX-License-Identifier: MIT
package com.anyconsole.core;

import android.os.ParcelFileDescriptor;
import android.view.Surface;

// Contract between the shell and each core (plugin APK).
//
// The core exposes an exported Service with <action android:name="com.anyconsole.CORE"/>
// and returns an implementation of this interface in onBind(). The shell finds the
// cores with PackageManager.queryIntentServices(ACTION) and connects via bindService().
//
// Binary compatibility: new methods only go AT THE END of the interface, and
// API_VERSION goes up with them. Never reorder or remove methods.
interface ICore {
    // ---- Shared constants (generated for Java, Kotlin and C++/NDK) ----

    const int API_VERSION = 9;

    const String ACTION = "com.anyconsole.CORE";

    // <meta-data> keys inside the core's <service>.
    const String META_CONSOLE = "com.anyconsole.core.CONSOLE";       // e.g. "ps2", "gba"
    const String META_EXTENSIONS = "com.anyconsole.core.EXTENSIONS"; // e.g. "iso,chd,bin" or "*"
    // Optional, read by the core itself (LibretroCoreService) and by the
    // downloaded core package (package-cores.ps1 in the cores repository).
    // libretro options with our own value, "key=value;key=value".
    const String META_OPTIONS = "com.anyconsole.core.OPTIONS";
    // Environment variables before the load, "NAME=value;...". $saves and $system
    // become the core's folders.
    const String META_ENV = "com.anyconsole.core.ENV";

    // setOption keys (API_VERSION 2) defined by the contract.
    const String OPTION_AUDIO = "anyconsole.audio";
    const String OPTION_THROTTLE = "anyconsole.throttle";
    const String OPTION_CAPTURE = "anyconsole.capture";
    const String OPTION_ROM_NAME = "anyconsole.rom_name";
    const String OPTION_SCALE = "anyconsole.scale";
    const String OPTION_FILTER = "anyconsole.filter";
    // API_VERSION 7: image aspect ratio, zoom and position.
    const String OPTION_ASPECT = "anyconsole.aspect";
    const String OPTION_ZOOM = "anyconsole.zoom";
    const String OPTION_ALIGN = "anyconsole.align";
    // API_VERSION 7: screen effect, "none", "scanlines" (CRT TV) or
    // "lcd" (handheld grid). No effect with Vulkan.
    const String OPTION_EFFECT = "anyconsole.effect";
    // API_VERSION 7: game speed, "1" normal, "2" fast-forward, "0.5"
    // slow motion (0.1 to 16). Away from 1 the sound is muted.
    const String OPTION_SPEED = "anyconsole.speed";
    // "on": fast-forward keeps the sound (pieces of it, at their own pitch)
    // instead of muting it. Slow motion and rewind stay silent. Applies right
    // away. An older adapter ignores it.
    const String OPTION_FAST_AUDIO = "anyconsole.fast_audio";
    // API_VERSION 7: rewind. REWIND "on" turns on the tape (keeps the
    // recent states); REWINDING "on" while the rewind button is
    // held. A state larger than 16 MB does not go on the tape.
    const String OPTION_REWIND = "anyconsole.rewind";
    const String OPTION_REWINDING = "anyconsole.rewinding";
    // API_VERSION 7: run-ahead, "0" to "4" frames. Removes input lag by
    // running frames ahead; costs (n + 1) times the processing.
    const String OPTION_RUNAHEAD = "anyconsole.runahead";
    // Controller type on every port: a libretro device id as text, the core's
    // own subclasses included (Dolphin on Wii: "1" upright Wii Remote, "513"
    // sideways, "769" with Nunchuk, "1025" Classic Controller). "0" or absent:
    // the plain joypad. Applies right away. An older adapter ignores it.
    const String OPTION_DEVICE = "anyconsole.device";
    // "on": the phone's accelerometer and gyroscope reach the core through the
    // libretro sensor interface, for player 1 (InputChannel.writeMotion).
    // Applies right away. An older adapter ignores it.
    const String OPTION_MOTION = "anyconsole.motion";
    // Only the shell's own core service (GitHub build) understands it: which
    // downloaded core to load. Comes before everything else.
    const String OPTION_RUNTIME_CORE = "anyconsole.runtime_core";

    // Button bitmask of the input channel (InputChannel / anyconsole_ipc.h).
    const int BUTTON_UP     = 1;
    const int BUTTON_DOWN   = 2;
    const int BUTTON_LEFT   = 4;
    const int BUTTON_RIGHT  = 8;
    const int BUTTON_A      = 16;
    const int BUTTON_B      = 32;
    const int BUTTON_X      = 64;
    const int BUTTON_Y      = 128;
    const int BUTTON_L1     = 256;
    const int BUTTON_R1     = 512;
    const int BUTTON_L2     = 1024;
    const int BUTTON_R2     = 2048;
    const int BUTTON_L3     = 4096;
    const int BUTTON_R3     = 8192;
    const int BUTTON_START  = 16384;
    const int BUTTON_SELECT = 32768;

    // ---- Methods (API_VERSION 1) ----

    // Contract version the core implements. The shell rejects cores with a
    // version higher than its own.
    int getApiVersion();

    // The shell opens the file and passes the descriptor; the core does not need
    // storage permission. The core owns the descriptor and must close it.
    void loadGame(in ParcelFileDescriptor rom);

    // Surface the core renders to directly. Receives null when the shell's
    // view is destroyed: the core must stop drawing and release the previous one.
    void setSurface(in Surface surface);

    byte[] saveState();
    void loadState(in byte[] state);

    // Shared memory region with the controller state, written by the shell
    // on every event and read-only for the core. The core opens it with
    // InputChannel.open() (Kotlin) or aci_input_open() (C), reads it once per
    // frame, and closes this descriptor. No binder call per event.
    void setInputChannel(in ParcelFileDescriptor channel);

    // ---- API_VERSION 2 ----

    // Key/value option, called before loadGame. "anyconsole.*" keys belong to
    // the contract (below); the others go to the core (e.g. libretro core
    // options, "mgba_skip_bios" = "ON"). An unknown key is ignored.
    //   anyconsole.audio    "on" (default) | "off": no sound output
    //   anyconsole.throttle "on" (default) | "off": runs as fast as possible
    //   anyconsole.capture  "off" (default) | "on": the Surface is a capture one
    //                       (ImageReader RGBX_8888): frame without bars, always RGBX
    //   anyconsole.rom_name file name of the game (e.g. "Game.nes"). The fd
    //                       does not tell the extension, and some cores need it.
    //   anyconsole.scale    "fit" (default) | "integer" | "stretch": the image
    //                       fits the screen with bars, at an integer multiple, or
    //                       stretched. Also applies while the game is running.
    //   anyconsole.filter   "smooth" (default) | "sharp": smooth or sharp
    //                       pixels when scaling up. Also applies while the game is running.
    //   anyconsole.aspect   "core" (default: the core's) | "square" (square
    //                       pixels) | "W:H" (e.g. "4:3", "16:9"). Applies immediately.
    //   anyconsole.zoom     "100" (default) to "300": zoom %, cropping the
    //                       frame's borders. Applies immediately.
    //   anyconsole.align    "center" (default) | "top" | "bottom": where the image
    //                       sits when there is spare vertical screen. Applies immediately.
    void setOption(String key, String value);

    // ---- API_VERSION 3 ----

    // Another file of the same game, called before loadGame, one per file:
    // the tracks of a .cue, the .cue files of a .m3u, the .sub of an .img. The main
    // game still goes through loadGame (with its name in anyconsole.rom_name).
    // `name` is just the file name, as the .cue/.m3u refers to it (e.g.
    // "Game (Track 2).bin"); the core sees all the files in the same folder.
    // The core owns the descriptor and must close it. They last until the next loadGame.
    void addFile(String name, in ParcelFileDescriptor file);

    // ---- API_VERSION 4 ----

    // Restarts the game, like the console's reset button. False if the core
    // cannot (no game, or no retro_reset).
    boolean reset();

    // ---- API_VERSION 5 ----

    // Options the core itself offers, for the shell's menu, after
    // loadGame. JSON: [{"key","desc","value","values":["a","b"]}], in the core's
    // order; "value" is the current one. Changing one is setOption(key, value) — it applies
    // immediately or only on the next game, depending on the core. "[]" if there are none.
    String getOptions();

    // ---- API_VERSION 6 ----

    // File-based save state. The saveState()/loadState() one goes whole in a
    // single binder call, which cannot exceed ~1 MB: a PS2, PSP, N64 or
    // Dreamcast state is tens of MB. The shell opens the file and passes the
    // descriptor; the core owns it and must close it.
    // Writes the state to `file` (open for writing, empty). False if the core
    // does not save state.
    boolean saveStateTo(in ParcelFileDescriptor file);
    // Reads the state from `file` (open for reading). False if the core refused.
    boolean loadStateFrom(in ParcelFileDescriptor file);

    // ---- API_VERSION 7 ----

    // Counters since loadGame, for the shell's FPS counter, which reads them from
    // time to time and divides the difference by the elapsed time. JSON:
    //   {"runs": N, "frames": N, "fps": 59.94}
    //   runs   emulated frames (retro_run)
    //   frames new frames delivered to the screen (without the repeated ones)
    //   fps    the console's native rate; runs/s divided by it is the speed
    // A field the core does not know is left out; "{}" without a game.
    String getStats();

    // Rumble the game is requesting right now on the port (0 to 3): (strong << 8) | weak,
    // each motor from 0 to 255. -1 if the core does not rumble (it did not request the
    // libretro rumble interface): the shell stops asking until the next game.
    int getRumble(int port);

    // The game's discs, for swapping discs. JSON:
    //   {"index": 0, "count": 2, "labels": ["Disc 1", null]}
    // null label: the shell shows "Disc N". "{}" if the core does not swap discs.
    String getDiscs();

    // Switches to disc `index` (opens the tray, swaps and closes it). False if refused.
    boolean setDisc(int index);

    // Enabled cheats, in the core's format (Game Genie, Action Replay,
    // GameShark...). Replaces the previous ones; empty turns them all off. False if
    // the core has no cheats.
    boolean setCheats(in String[] codes);

    // RetroAchievements. The shell passes the account through setOption before
    // loadGame (CHEEVOS_*); the core identifies the game and watches its memory.
    // The core has no network: the HTTP requests come out in pollCheevos, the shell
    // makes them and returns the response with answerCheevos. In hardcore the core
    // refuses loading state, cheats, rewind and slow motion.
    const String OPTION_CHEEVOS_USER = "anyconsole.cheevos_user";
    const String OPTION_CHEEVOS_TOKEN = "anyconsole.cheevos_token";
    const String OPTION_CHEEVOS_HARDCORE = "anyconsole.cheevos_hardcore"; // "on" | "off"
    // RetroAchievements console id (rc_consoles.h); "0": by the extension.
    const String OPTION_CHEEVOS_CONSOLE = "anyconsole.cheevos_console";

    // Requests and events since the last call. JSON:
    //   {"active": true,
    //    "requests": [{"id": 1, "url": "...", "post": "...", "type": "..."}],
    //    "events": [{"kind": 1, "id", "title", "description", "points", "badge", "extra"}]}
    // kind: 1 achievement, 2/3/4 leaderboard started/failed/submitted, 5 game
    // completed, 6 game identified (extra "unlocked/total points/total"),
    // 7 failed (login or game), 8 server error, 9 no connection,
    // 10 reconnected, 11 progress (extra "3/10"), 12/13 challenge shows/hides.
    // "{}" if the core has no achievements.
    String pollCheevos();

    // HTTP response to request `id`: status (0 if there was no response) and body (UTF-8).
    void answerCheevos(int id, int status, in byte[] body);

    // The game's achievements, for the menu. JSON:
    //   {"hardcore": false, "items": [{"id", "title", "description", "points",
    //    "unlocked", "badge", "progress", "bucket"}]}
    // "{}" without an identified game.
    String getCheevos();

    // ---- API_VERSION 8 ----

    // GPU driver the user picked in the shell, called before loadGame. `zip` is
    // a driver package in the libadrenotools format (a .zip with a meta.json
    // whose "libraryName" names the Vulkan .so); null means the system driver.
    // `id` names the package and stays the same for the same file, so the core
    // can keep its unpacked copy between games and skip `zip`'s bytes. The
    // driver must be unpacked inside the core's own files: Android only loads
    // a library from the app's own storage. The core owns the descriptor and
    // must close it. False if the core does not load custom drivers.
    boolean setGpuDriver(String id, in ParcelFileDescriptor zip);

    // ---- API_VERSION 9 ----

    // Online play with rollback (light consoles). Both devices load the same game; the
    // shell owns the socket (the core has no network) and just carries the lines
    // below between the two cores.
    //
    // Starts a session on both devices at the same moment of the game. The host
    // passes sendState = true and a file open for writing: the core writes its state
    // there and the shell sends the file to the guest, which passes it with
    // sendState = false (open for reading) and starts from that very state.
    // `players` 2 to 4, `localPlayer` this device's player (0 = the host),
    // `inputDelay` frames between a press and it counting (0 to 8) and `window`
    // most frames run on guessed pads before waiting (up to 12): all the same on
    // both devices. False if the core can't (no game, no state, hardcore
    // achievements). The core owns the descriptor and must close it.
    boolean netplayStart(int players, int localPlayer, int inputDelay, int window,
                         in ParcelFileDescriptor state, boolean sendState);

    // Ends the session; the game goes on by itself.
    void netplayStop();

    // Lines that came from the other device, in order, as netplayPull gave them there.
    void netplayPush(String lines);

    // What the core has to say since the last call, one line each ("" if nothing):
    //   I <player> <frame> <buttons> <a0> .. <a5>   this device's pad: send it on
    //   C <frame> <hash>                            state fingerprint: send it on
    //   D <frame>                                   the sides disagree from here (only for the shell)
    // The shell polls this every few milliseconds while a session is on.
    String netplayPull();

    // Streaming mode, for consoles too heavy for rollback (GameCube, Wii, PS2): the shell
    // sends the game's picture (it reads the Surface itself) and sound to another device,
    // which only shows them and sends its pad back. The picture needs nothing from the core;
    // the sound does, because only the core holds it.
    //
    // Starts copying the game's sound and returns its sample rate in Hz; 0 if there is no
    // game or the core has no sound. The format is always 16-bit little-endian stereo.
    int streamAudioStart();

    // The sound since the last call (interleaved stereo, 4 bytes per frame); empty if none.
    // At most about a second is kept if nobody asks.
    byte[] streamAudioPull();

    void streamAudioStop();
}

