// SPDX-License-Identifier: MPL-2.0
//! Audio output through AAudio, in the core's own process.
//!
//! AAudio pulls the samples through a callback (that's the mode that gets the
//! mixer's fast path, with bursts of a few milliseconds). The emulation pushes
//! each frame into a queue and waits when the queue goes past the target: that
//! is what sets the emulation pace (audio sync).

use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering::*};
use std::time::{Duration, Instant};

use crate::android::*;
use crate::resample::Resampler;
use crate::ring::Ring;

/// State shared with the callback (AAudio's real-time thread).
struct Shared {
    ring: Ring,
    /// Output device changed or went away (headphones, Bluetooth): reopen.
    disconnected: AtomicBool,
    /// Callbacks that found the queue empty (audible pop).
    underruns: AtomicU32,
    /// The callback has run since the last start: the stream is taking samples.
    flowing: AtomicBool,
}

pub struct Audio {
    stream: *mut AAudioStream,
    started: bool,
    core_rate: f64,
    fps: f64,
    /// Only exists when the core's rate differs from the device's.
    resampler: Option<Resampler>,
    /// How many samples to leave in the queue before running the next frame.
    target: usize,
    /// Box: the callback keeps the address, which must stay fixed.
    shared: Box<Shared>,
    /// Frames in a row that waited the whole [`WAIT_LIMIT`] for a queue that did not drain.
    starved: u32,
    /// When the stream was last asked to start.
    started_at: Instant,
    /// The time the stream took to start has been logged since the last start.
    startup_logged: bool,
}

// SAFETY: AAudioStream can be used from any thread; the host serializes with a Mutex.
unsafe impl Send for Audio {}

/// Longest the emulation waits for the queue to drain (stream stuck or stopped).
const WAIT_LIMIT: Duration = Duration::from_millis(100);

/// Frames in a row that hit [`WAIT_LIMIT`] before the stream is reopened: the system can pause
/// the track on its own (the stream still says it is started), and then every frame would wait
/// the full limit, a slow game with no sound, until the next pause and resume from the menu.
const STARVED_FRAMES: u32 = 3;

/// Longest a started stream may go without asking for samples before it is reopened.
const STARTUP_LIMIT: Duration = Duration::from_secs(1);

unsafe extern "C" fn data_callback(
    _stream: *mut AAudioStream,
    user: *mut c_void,
    data: *mut c_void,
    frames: i32,
) -> i32 {
    // SAFETY: `user` is the Shared of the Audio that owns the stream, alive until
    // close; `data` holds `frames` stereo i16 frames.
    let (shared, out) = unsafe {
        (&*(user as *const Shared), core::slice::from_raw_parts_mut(data as *mut i16, frames.max(0) as usize * 2))
    };
    if !shared.flowing.load(Relaxed) {
        shared.flowing.store(true, Release);
    }
    let got = shared.ring.pop(out);
    if got < out.len() {
        out[got..].fill(0);
        shared.underruns.fetch_add(1, Relaxed);
    }
    AAUDIO_CALLBACK_RESULT_CONTINUE
}

unsafe extern "C" fn error_callback(_stream: *mut AAudioStream, user: *mut c_void, _error: i32) {
    // SAFETY: same as above. Can't close the stream here; the emulation reopens it.
    unsafe { &*(user as *const Shared) }.disconnected.store(true, Release);
}

impl Audio {
    /// Opens a 16-bit stereo stream at the device's native rate (the only one
    /// the low-latency path accepts) and converts the core's rate.
    pub fn open(core_rate: f64, fps: f64) -> Option<Audio> {
        if core_rate <= 0.0 {
            return None;
        }
        let fps = if fps > 1.0 { fps } else { 60.0 };
        // Queue for ~4 video frames at 48 kHz (room to spare for higher rates).
        let capacity = ((192_000.0 / fps) as usize * 2).max(8192);
        let shared = Box::new(Shared {
            ring: Ring::new(capacity),
            disconnected: AtomicBool::new(false),
            underruns: AtomicU32::new(0),
            flowing: AtomicBool::new(false),
        });
        let mut audio = Audio {
            stream: core::ptr::null_mut(),
            started: false,
            core_rate,
            fps,
            resampler: None,
            target: 0,
            shared,
            starved: 0,
            started_at: Instant::now(),
            startup_logged: false,
        };
        audio.open_stream().then_some(audio)
    }

    fn open_stream(&mut self) -> bool {
        // SAFETY: builder and stream are created, checked and released here; the
        // pointer to Shared lives until Drop, which closes the stream first.
        unsafe {
            let mut builder = core::ptr::null_mut();
            if AAudio_createStreamBuilder(&mut builder) != AAUDIO_OK {
                return false;
            }
            AAudioStreamBuilder_setChannelCount(builder, 2);
            AAudioStreamBuilder_setFormat(builder, AAUDIO_FORMAT_PCM_I16);
            AAudioStreamBuilder_setPerformanceMode(builder, AAUDIO_PERFORMANCE_MODE_LOW_LATENCY);
            AAudioStreamBuilder_setUsage(builder, AAUDIO_USAGE_GAME);
            let user = &*self.shared as *const Shared as *mut c_void;
            AAudioStreamBuilder_setDataCallback(builder, data_callback, user);
            AAudioStreamBuilder_setErrorCallback(builder, error_callback, user);
            let mut stream = core::ptr::null_mut();
            let result = AAudioStreamBuilder_openStream(builder, &mut stream);
            AAudioStreamBuilder_delete(builder);
            if result != AAUDIO_OK || stream.is_null() {
                log(LOG_WARN, &format!("AAudio did not open (error {result})"));
                return false;
            }

            let rate = AAudioStream_getSampleRate(stream);
            let burst = AAudioStream_getFramesPerBurst(stream).max(1);
            // AAudio buffer at the safe minimum (2 bursts); the slack lives in
            // our queue, which the emulation keeps at ~1 video frame.
            let buffer = AAudioStream_setBufferSizeInFrames(stream, burst * 2);
            let per_frame = (rate as f64 / self.fps).ceil() as usize;
            self.target = ((per_frame + burst as usize * 2) * 2).min(self.shared.ring.capacity() / 2);
            self.resampler =
                ((rate as f64 - self.core_rate).abs() > 0.5).then(|| Resampler::new(self.core_rate, rate as f64));
            log(
                LOG_INFO,
                &format!(
                    "AAudio: {rate} Hz (core {:.0} Hz), burst {burst}, buffer {buffer}, target queue {} frames",
                    self.core_rate,
                    self.target / 2
                ),
            );
            self.stream = stream;
            self.shared.disconnected.store(false, Release);
            true
        }
    }

    fn close_stream(&mut self) {
        if !self.stream.is_null() {
            // SAFETY: stream opened in open_stream; close waits for the callback to finish.
            unsafe { AAudioStream_close(self.stream) };
            self.stream = core::ptr::null_mut();
        }
    }

    pub fn start(&mut self) {
        if !self.started && !self.stream.is_null() {
            self.shared.flowing.store(false, Release);
            self.started_at = Instant::now();
            self.startup_logged = false;
            // SAFETY: valid stream.
            unsafe { AAudioStream_requestStart(self.stream) };
            self.started = true;
        }
    }

    /// The stream is taking samples, so waiting on the queue holds the emulation to its pace.
    /// Right after a start (the game comes back from the menu or the background) AAudio takes up
    /// to about a hundred milliseconds to ask for the first samples: until then the emulation
    /// keeps its pace on the clock, or the first frame would wait the whole [`WAIT_LIMIT`].
    pub fn flowing(&self) -> bool {
        self.started && self.shared.flowing.load(Acquire)
    }

    pub fn pause(&mut self) {
        if self.started && !self.stream.is_null() {
            // SAFETY: same as above.
            unsafe { AAudioStream_requestPause(self.stream) };
            self.started = false;
            let underruns = self.shared.underruns.swap(0, Relaxed);
            if underruns > 0 {
                log(LOG_INFO, &format!("audio: {underruns} callbacks without samples since the last start"));
            }
        }
    }

    /// Queues interleaved samples (L, R, L, R...) and waits for the queue to
    /// drop to the target. That wait is what holds the emulation to its pace.
    pub fn write(&mut self, samples: &[i16]) {
        self.queue(samples, true);
    }

    /// Fast forward with sound: queues the frame only if the queue is at the
    /// target and returns at once. The emulation runs ahead of the sound, so
    /// most frames are dropped and what plays are whole pieces at their own
    /// pitch, with the delay of normal play.
    pub fn write_now(&mut self, samples: &[i16]) {
        self.queue(samples, false);
    }

    fn queue(&mut self, samples: &[i16], wait: bool) {
        if self.shared.disconnected.load(Acquire) {
            log(LOG_INFO, "audio output changed, reopening the stream");
            self.close_stream();
            self.started = false;
            if !self.open_stream() {
                return;
            }
        }
        self.start();
        if !self.shared.flowing.load(Acquire) {
            if self.started_at.elapsed() > STARTUP_LIMIT {
                // A stream that never asks for samples is opened anew.
                self.restart_stream();
            }
        } else if !self.startup_logged {
            // How long the system took to start the stream (seen at the next frame).
            self.startup_logged = true;
            log(LOG_INFO, &format!("audio: asked for samples {} ms after the start", self.started_at.elapsed().as_millis()));
        }
        let samples = match self.resampler.as_mut() {
            Some(r) => r.process(samples),
            None => samples,
        };
        let ring = &self.shared.ring;
        let deadline = Instant::now() + WAIT_LIMIT;
        let mut rest = &samples[..samples.len() & !1];
        if !self.shared.flowing.load(Acquire) {
            // Not taking samples yet: queue what fits under the target and let the clock keep
            // the pace (see `flowing`).
            if ring.len() <= self.target {
                ring.push(rest);
            }
            return;
        }
        if !wait {
            if ring.len() <= self.target {
                ring.push(rest);
            }
            return;
        }
        let mut timed_out = false;
        loop {
            rest = &rest[ring.push(rest)..];
            if rest.is_empty() && ring.len() <= self.target {
                break;
            }
            if Instant::now() > deadline {
                timed_out = true; // stream stopped: drop instead of stalling the emulation
                break;
            }
            std::thread::sleep(Duration::from_micros(500));
        }
        if !timed_out {
            self.starved = 0;
        } else {
            self.starved += 1;
            if self.starved >= STARVED_FRAMES {
                self.restart_stream();
            }
        }
    }

    /// The queue stopped draining without an error from the system: opens the stream anew.
    fn restart_stream(&mut self) {
        log(LOG_INFO, "audio: the queue does not drain, reopening the stream");
        self.starved = 0;
        self.close_stream();
        self.started = false;
        if self.open_stream() {
            self.start();
        }
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.close_stream();
    }
}
