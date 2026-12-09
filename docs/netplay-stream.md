# Streaming mode (GameCube, Wii, PS2)

Rollback needs the whole game to run on both devices and to be re-run several frames per
tick. The heavy consoles can't do that on a phone, so for them the game runs **only on the
host**. The guest is a viewer: it shows the host's picture, plays its sound and sends its pad
back, which the host feeds to the game as another player.

Nothing here touches the cores' graphics paths (software, GLES, Vulkan). The host reads what is
already on screen and the guest has no core at all.

## Video

The host's game view is a `SurfaceView` the core draws on. The shell copies it with
`PixelCopy` (the same call that takes screenshots) about 30 times a second, draws the copy on
the **input Surface of a `MediaCodec` H.264 encoder** (`lockHardwareCanvas`) and sends the
encoded packets. The picture is scaled to at most 1280 on the long side, in multiples of 16.

Earlier idea, not used: give the core a second Surface to draw on. It would be faster but it
means changing `hw.rs`, `hwvk.rs` and the software path in every core.

- `VideoEncoder`: CBR, no B-frames, own thread, keyframe on request.
- `VideoDecoder` (guest): low-latency decode straight onto the viewer's Surface.
- `JitterPolicy` (guest): a gap in the sequence, a frame that arrives too late, or the Surface
  going away means "drop until the next keyframe", and the guest asks for one
  (`KeyframeRequest`, at most every 500 ms).

## Audio

`ICore.streamAudioStart/Pull/Stop` (API 9). While started, the core's `write_audio` also copies
the samples into a buffer (about one second at most; the oldest are dropped). The shell polls it
every 15 ms and sends them as `Audio` packets: raw PCM, 16-bit little-endian stereo, at the
sample rate the `Config` packet announces. The guest writes them to an `AudioTrack` without
blocking (what doesn't fit is dropped instead of becoming delay).

Cores that don't implement it (the test pattern) report a sample rate of 0: the stream
has no sound.

## Input

The guest sends `Input` packets (buttons, both sticks, triggers, pointer) when anything changes
and repeats a held pad every 250 ms. On the host `GuestInput` gives the guest a free port (it
asks for player 2) and, if no packet comes for 2 s with something held, lets it go. When the
stream ends the guest's pad is neutralised. Player 1 is always the host's own on-screen
controller.

The guest shows the on-screen controller of the host's console (the `Config` packet carries
the console key), with the guest's own touch layout, and also takes physical controllers.

## Protocol

One TCP connection (port 55436, one above the rollback link), big-endian, a type byte and the
payload: `Hello(version)`, `Config(width, height, sampleRate, console)`, `Video(seq, ptsUs,
keyframe, data)`, `Audio(ptsUs, data)`, `KeyframeRequest`, `Input(...)`. `STREAM_PROTOCOL_VERSION`
is 1. The host's send queue is bounded: if the guest can't keep up, packets are dropped and a
keyframe is requested.

## Use

Host: game menu → Online → *Start streaming*; the page lists the addresses (Tailscale first).
Guest: Settings → General → *Stream the game* → type the address → *Watch*. Back leaves.

## Not done / not measured

- Measured on a POCO F6 Pro, host streaming to a PC over Wi-Fi (a Python viewer speaking the
  protocol, 12 s each): Celeste on mGBA 29.7 fps, 0.65 Mbit/s; Black on LRPS2 (PS2) 29.8 fps,
  no sequence gaps, first picture after 0.18 s. Not measured: end-to-end latency with a real
  guest, battery and heat on the host, the guest app itself (decoder, controller, Wii).
- While the host's menu is open the core is paused and the view stops changing: the guest sees a
  still picture.
- One guest at a time. No password: anyone who can reach the port can watch and play.
- No adaptive bitrate: variable bitrate averaging 12 Mbit/s. At 4 Mbit/s constant, a PS2 game in motion fell apart into blocks (measured on a phone); a still pixel-art game stays far below the cap. Heavy on a mobile connection.
