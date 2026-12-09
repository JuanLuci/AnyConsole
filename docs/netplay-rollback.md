# Netplay Rollback Engine

## Overview
The rollback engine (`runtime/retro/src/netplay.rs`) enables lag-less multiplayer over the network. It maintains a circular buffer of states and inputs for each player. When a remote input arrives for a past frame and differs from the predicted input (which assumes the last known input is held), the engine restores the state at that past frame and silently re-simulates up to the current frame.

## Integrating with `host.rs`
To use this in the host:

1. **Initialization**: Create a `Rollback` instance configured with the number of players, local player index, input delay, and max window size. The host receives the initial saved state from the host player.
2. **Input Loop**: Instead of immediately simulating the frame:
   - Poll local inputs and pass them via `rollback.add_local_input(pad_state)`. The returned frame number is the frame where this input will actually be applied (taking input delay into account).
   - Feed remote inputs arriving from the Kotlin shell via `rollback.add_remote_input(player, frame, pad_state)`.
3. **Advancing Frame**: Call `rollback.advance(&mut emu)`.
   - If it returns `AdvanceResult::Stall`, the remote player is lagging beyond the max rollback window. The host should skip audio/video presentation and wait (do not advance the emulator).
   - If it returns `AdvanceResult::Advanced(n)`, `n` frames were re-simulated (with `FRAME_QUIET`). The last frame simulated is the current real frame and should be presented with video and audio.
4. **Quiet Flag / Re-simulation**: The `Emulator` trait has a `set_quiet` method. In `host.rs`, map this to toggle `FRAME_QUIET` for `run_ahead` scenarios so that re-simulated frames do not produce audio or video artifacts.
5. **Desync Detection**: Check `rollback.local_checksums()` to send local state hashes to peers. Receive remote hashes via `rollback.remote_checksum()`. If `rollback.desync()` returns `Some(frame)`, alert the players or trigger a resync.

## Performance
The cost of `save()` and `load()` per frame is critical, as a rollback window of 8 frames may require up to 8 back-to-back load/advance cycles. State payloads should be minimized and memory copying should be optimized.

## What's missing / Next steps
- **Host implementation**: Map the `Emulator` trait to the actual libretro core in `host.rs`.
- **Network layer integration**: The Kotlin shell must bridge remote UDP packets (inputs, checksums) to the IPC channels for the Rust runtime.
- **Resync mechanism**: Logic to recover from a desync event (e.g., pausing the game, fetching a full state payload from the host).
