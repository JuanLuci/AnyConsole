# Rollback netplay engine

`runtime/retro/src/netplay.rs` is the core of online play for the light consoles (up to the PS1 / N64 /
Saturn generation, plus arcade). It knows nothing about libretro or the network. The game runs ahead on
*predicted* pads for the other players (their last pad held); when the real pad arrives and differs, the
engine loads the saved state of that frame and re-simulates up to the present, silently. Nobody waits
for the network unless the other side is more than `max_window` frames behind.

## The contract

- `Rollback::new(players, local_player, input_delay, max_window)`: 2 to 4 players. **Both sides must use
  the same `input_delay`** (frames between pressing a button and it counting; 0 to 8) and the same
  `max_window` (8 is a good start).
- Each frame, the host does, in order:
  1. `add_remote_input(player, frame, pad)` for every pad that arrived. **In order per player, without
     gaps** (TCP, or UDP with sequence numbers and resend).
  2. `add_local_input(pad)`. It returns `Some(frame)`: send `(frame, pad)` to the other side. `None` means
     this frame already had its pad (the call is a repeat after a `Stall`): don't send again.
  3. `advance(&mut emulator)`.
- `AdvanceResult::Stall`: nothing ran, the game just waits and the host tries again next tick (the
  pad of step 2 is kept). `Advanced(n)`: one frame ran and is shown; `n` earlier frames were
  re-simulated first (quietly, via `Emulator::set_quiet(true)`).
- With `input_delay > 0` nobody sends frames `0..input_delay`: they are empty pads on every side.

## Desync detection

`local_checksums()` returns, once each, `(frame, hash)` of states that can no longer change (every pad
before them is real). Send them to the other side and feed what it sends to `remote_checksum(frame,
hash)`. `desync()` returns the first frame where they disagree, or where a pad contradicted one already
confirmed, or where this side could not repair a prediction. Interval: 60 frames by default
(`with_checksum_interval`).

## How it is wired

- **Core** (`runtime/retro`): `netsession.rs` wraps the engine and speaks text lines; `host.rs` has
  `NetEmu` (the `Emulator` over the running core: `save`/`load` are the serialize calls the run-ahead code
  uses, `advance` is one `retro_run`, `set_quiet` sets `FRAME_QUIET` and `FRAME_HIDDEN`, so a replayed
  frame is neither shown nor heard) and `net_frame`, which replaces the plain `retro_run` in the loop while
  a session is on. On a stall the loop sleeps 1 ms and tries again. While a session is on, `input_poll`
  leaves the pads alone (the engine writes every player's pad into its port; this device's own pad is
  read from the shell's input channel, port 0), and rewind, fast forward, slow motion and run-ahead are off.
- **Binder** (`ICore` API 9): `netplayStart(players, localPlayer, inputDelay, window, state, sendState)`,
  `netplayStop()`, `netplayPush(lines)`, `netplayPull()`. Lines out of the core: `I <player> <frame>
  <buttons> <6 axes as f32 bits>` (this device's pad), `C <frame> <hash>` (state fingerprint) and
  `D <frame>` (desync, for the shell only). `I` and `C` go to the other device as they are and come back
  through `netplayPush` there.
- **Shell** (`shell/.../netplay`): `NetLink` owns the socket (cores have no internet permission). After the
  connection check the host's *Play together* does `netplayStart(sendState = true)`, which writes the
  core's state to a file; the state goes to the guest in a `Begin` message and the guest starts from it with
  `sendState = false`. From then on a pump thread carries `netplayPull` lines to the other side's
  `netplayPush` (every 3 ms). The host is player 1, the guest player 2, with `inputDelay` 2 and `window` 8.
- **The pads travel two ways at once** (since protocol 3, `NetLines.kt` / `padlink.rs`). Each `I`/`C` line gets a
  sequence number and goes in a TCP `Lines` message (which always arrives) and in a UDP datagram on the same
  port number that repeats the newest 32 lines. The receiver hands each line to the core once and in order,
  whichever copy comes first. Why: on Wi-Fi the PC lost about 2% of its TCP segments, and every loss held the
  whole stream for 300 ms or more (Windows' minimum retransmission timeout), which the players saw as
  stutters of up to a second. A lost datagram costs nothing: the next one, 16 ms later, carries the same
  lines. The guest sends to the address it connected to; the host learns the guest's address from its first
  datagram (the guest sends an empty one when the game starts). Datagrams carry the game's token (random,
  from `Begin`), so a stray or earlier game's datagram doesn't count. If UDP is blocked the game runs on TCP
  alone, as before.
- A session needs a core that can serialize, and refuses hardcore achievements. A core on API < 9 only
  checks the connection.

## Core options

Both devices must run the same emulation, and some core options change it (a region, a CPU timing, a
hack). The connection check refuses another protocol, core or game, but not other options: a phone and a
PC differ in some of them by nature, so different options are a **warning**, never a refusal. The app
never changes a player's options by itself.

- **On the wire** (protocol 4): right after its `Hello`, each side sends an `Options` message with the key
  and current value of every option its core declared (`ICore.getOptions` on Android, `get-options` on
  Windows), in the core's order. Tag 7, then an `int` with the size of what follows, then an `int` count
  and each key and value as `writeUTF`. The size is at most `MAX_OPTIONS` (64 KiB): the writer leaves out
  options that don't fit, and the reader refuses a bigger one before allocating anything. Each side
  checks the other's protocol before reading on, so an older version is still told apart by its `Hello`;
  Windows answers with its own `Hello` before that check, so the other side learns the versions differ
  too, and sends `Options` only to the same version.
- **Changed while connected** (`NetLink.updateOptions`, `Online::set_options`): when a player changes an
  option from the game menu, before or during a game, that side sends `Options` again with the whole list,
  and both compare again; values that match again clear the warning. Android reads the list back from
  the core after the change (the core may not take a value as asked) and writes it to the socket on a
  thread of the link's; Windows reads it back too, and the session's thread sends it.
- **Comparing** (`OptionDiff.between` in `OptionDiff.kt`, `differing_options` in `online.rs`): the keys both
  sides have with different values, in this side's order. A key only one side has (another build of the
  core, or a core that reports none) is no warning, and neither is a key in the ignored list
  (`OptionDiff.IGNORED`, `IGNORED_OPTIONS`): options that never change the emulation, such as a
  renderer. That list starts empty; each key added needs a link to the core's code that shows it, and
  both lists must stay the same.
- **What the players see**: on Android the online page lists the options that differ (the first three,
  then how many more), with the value on each side, as soon as the devices are connected, before the host
  presses *Play together*; a difference that appears during a game shows as a short toast on both
  devices, since the players are in the game. On Windows the corner of the picture only says how many
  differ, and the *Play online* panel of the game menu lists them with both values; a Windows host starts
  the game as soon as the other device connects, so there it shows as the game starts. Keys and values
  come from the network and are cut on screen when very long. If the games later stop agreeing, the
  desync message names every option that differed at some point in the game, even one changed back since.
- Streaming is not affected: only one device runs the game there.

## Not done

- Measure per core how big the state is and how long a serialize takes; a console whose state is too
  big or slow here belongs to streaming mode.
- Reacting to `D`: today the menu only says the games stopped agreeing; it could resend the host's state.
- More than two devices (the engine handles 2 to 4 players; the link is one socket).

## On Windows

The corehost (`winhost`) runs the same engine: `net-start`, `net-stop`, `net-push` and `net-pull` in its line
protocol (`protocol.rs`) do what `netplayStart`, `netplayPush` and `netplayPull` do on Android, and the frame
loop goes through `NetSession` while a session is on. `online.rs` (in `winhost`) is the Windows end of
`NetLink.kt`: it speaks the same messages as `NetMessage.kt` (`netlink.rs`), keeps the connection on a thread of
its own and carries the pad lines between the socket and the corehost.

**Who speaks first.** Each side starts with a `Hello` (then its `Options`):

- A phone speaks as soon as it is connected, whether it hosts or joins (`NetLink.talk`), and checks that the
  other side's core is the same string as its own.
- A PC never speaks first when it hosts. It answers a phone's Hello with the phone's own core name, so a PC
  and a phone with different builds of mGBA still agree they run "the same core".
- A PC that joins waits 3 s (`PHONE_HELLO_WAIT`) for a Hello. If one comes, it answers as above. If none
  comes, the host is a PC, and this side speaks first.
- Between two PCs the core goes as `pc:<name>@<version>` (the name and version the core reports when the
  game loads). The `pc:` start tells a PC's Hello from a phone's, which never starts that way. Two PCs run
  the same builds, so a different core or version is refused on both sides ("runs another core"), right
  after a different game would be.
- A phone that hosts and takes more than those 3 s to speak gets the PC's `pc:` Hello and refuses it as
  another core; the PC then says the other device didn't introduce itself in time.

Nothing changed on the wire or on the phone for this: the messages, their bytes and `PROTOCOL` are the same.

In the Windows shell: open the game menu (Esc, or Select + Start), "Jogar online". "Hospedar" listens on
port 55435 and starts the game for both as soon as the other device connects; "Entrar" connects to the address
typed in the field (`192.168.1.13`, or `host:port`). The game keeps running while online (the menu does not pause
it), the corner of the picture says what is going on, and "Parar" leaves the game running alone again. The
keyboard and the controller play as player 1 on this side.

The test harness plays with a phone too, without a window:

```text
anyconsole-headless --core mgba_libretro.dll --rom game.gba --net-join 127.0.0.1:55435 --net-game <fingerprint>
anyconsole-headless --core mgba_libretro.dll --rom game.gba --net-host 55435 --net-game <fingerprint>
```

The fingerprint is `GameFingerprint.of` (SHA-256 of the size as text, the first and the last MiB). The PC
presses a different button every 0.3 s and writes the last frame to `<out>/net-final.png`. Its report says how
many pushes to the core came first by UDP and how many by TCP; `--net-tcp-only` turns UDP off to compare.

## Fingerprints and loading a state

A core may rebase some counters when it loads a state (mGBA's cycle counts change 8 bytes on the first
load, and stay put after). A game that was rolled back then holds other bytes than one that wasn't, though both
play the same, and the two sides roll back at different frames. Measured with a phone and a PC: the same
mGBA state, taken from ARM and from x86, is identical byte for byte, yet the fingerprints disagreed at the
first check. So `Emulator::save` serializes, loads the state back and serializes again, and the host loads
its own starting state back too.
