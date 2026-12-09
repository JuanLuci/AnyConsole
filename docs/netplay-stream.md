# Streaming Capture Investigation

## Video Capture
On Android, the core draws directly to the provided `Surface` (e.g., `eglCreateWindowSurface` in `runtime/retro/src/hw.rs:345` for OpenGL, and `vkCreateAndroidSurfaceKHR` in `runtime/retro/src/hwvk.rs:134` for Vulkan). To stream video to the network:

1. **PixelCopy (SurfaceView)**: Taking a snapshot of the `SurfaceView` from the UI thread every frame. Easy, no core changes needed, but slow and introduces latency.
2. **Secondary Core Surface (Recommended)**: The `MediaCodec` (encoder) provides an input `Surface`. We can pass this second `Surface` to the core via a new method in `ICore` (e.g., `setCaptureSurface`). The core (`hw.rs` / `hwvk.rs`) would then draw to both the main UI `Surface` and the encoder's `Surface`. This avoids `MediaProjection` permissions and is highly performant.
3. **MediaProjection**: Android's screen capture API. Requires user permission prompt every time and captures the whole screen/app, which is not ideal.

## Audio Capture
- **Future Work**: The core uses AAudio directly. For now, we will document this as a future task: audio should either be captured via Android 10+ `AudioPlaybackCapture` (requires MediaProjection/permissions) or the core should be modified to write to a shared ring buffer / IPC for the shell to read and stream.
