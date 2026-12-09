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

## Wiring it into `host.rs` (next step)

1. Implement `Emulator` over the libretro core: `save`/`load` are `serialize_into` and `retro_unserialize`
   (see `host.rs`, the run-ahead code), `advance` is one `retro_run` with the pads written for all ports,
   `set_quiet` maps to `env::FRAME_QUIET` (the same flag run-ahead uses; also mute audio).
2. The shell (Kotlin) owns the socket, as in `shell/.../netplay/NetLink.kt` (cores have no internet
   permission). Local pads go to the host through the existing input channel; remote pads and
   checksums come back through a small new shared-memory channel with frame numbers.
3. The game must start from the same state on both sides: the host sends its save state when the guest
   joins (after the core and game check `NetLink` already does).
4. A core is only fit if `serialize_size` is small and `retro_serialize` is fast: the engine saves one
   state per frame and loads/replays up to `max_window` states on a wrong guess. Measure per core
   (a PS1 state is ~3 MB: fine; a Dolphin or PS2 state is not, those use streaming).

## Not done

- The `Emulator` over the real core, the channel for remote pads, the initial state transfer.
- What to do on `desync()`: pause and resend the host's state.
- Spectators and more than one remote peer on separate sockets (the engine itself handles 2 to 4 players).
