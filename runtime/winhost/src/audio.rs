// SPDX-License-Identifier: MPL-2.0
//! Audio output through WASAPI (shared mode), in the core process.
//!
//! Same design as AAudio on Android (`runtime/retro/src/audio.rs`): an
//! audio thread, woken by the WASAPI event, takes samples from a lock-free
//! queue ([`Ring`]); emulation pushes each frame into the queue and waits when
//! it goes past the target. That wait is what paces the emulation.
//!
//! The stream is 16-bit stereo PCM at the device's mix format rate, with
//! `AUTOCONVERTPCM` (Windows converts to the internal format, usually float
//! and sometimes with more channels). The core's rate becomes the device's via
//! the [`Resampler`] here, as on Android.
//!
//! All COM objects live on the audio thread (MTA apartment); the emulation
//! thread only touches the queue and atomics.
//!
//! TODO: unify with Android's Audio when the libretro session becomes a
//! common crate; the only thing that differs between the two is the "device".

use core::ffi::c_void;
use core::ptr::null_mut;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::*};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use anyconsole_retro::resample::Resampler;
use anyconsole_retro::ring::Ring;

use crate::win::*;

/// Buffer requested from WASAPI: 20 ms (in 100 ns units).
const BUFFER_HNS: i64 = 200_000;
/// Maximum time emulation waits for the queue to drain (stream stuck or stopped).
const WAIT_LIMIT: Duration = Duration::from_millis(100);

/// State shared with the audio thread.
struct Shared {
    ring: Ring,
    stop: AtomicBool,
    /// Emulation wants sound (running). False = IAudioClient::Stop.
    playing: AtomicBool,
    /// Current device rate (can change if the device changes).
    rate: AtomicU32,
    buffer_frames: AtomicU32,
    /// Events that found the queue empty while the stream was playing (audible pop).
    underruns: AtomicU32,
}

pub struct Audio {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
    core_rate: f64,
    fps: f64,
    device_rate: u32,
    /// Only exists when the core's rate differs from the device's.
    resampler: Option<Resampler>,
    /// How many samples to leave in the queue before running the next frame.
    target: usize,
}

impl Audio {
    /// Opens the default output device. The stream only starts playing with
    /// [`Audio::set_playing`]`(true)`.
    pub fn open(core_rate: f64, fps: f64) -> Result<Audio, String> {
        if core_rate <= 0.0 {
            return Err("core sem taxa de áudio".into());
        }
        let fps = if fps > 1.0 { fps } else { 60.0 };
        // Queue for ~4 video frames at 192 kHz: plenty for any device.
        let capacity = ((192_000.0 / fps) as usize * 2).max(8192);
        let shared = Arc::new(Shared {
            ring: Ring::new(capacity),
            stop: AtomicBool::new(false),
            playing: AtomicBool::new(false),
            rate: AtomicU32::new(0),
            buffer_frames: AtomicU32::new(0),
            underruns: AtomicU32::new(0),
        });
        let (tx, rx) = mpsc::channel();
        let thread = {
            let shared = Arc::clone(&shared);
            std::thread::Builder::new()
                .name("wasapi".into())
                .spawn(move || audio_thread(shared, tx))
                .map_err(|e| format!("thread de áudio: {e}"))?
        };
        let (rate, buffer) = match rx.recv_timeout(Duration::from_secs(5)) {
            Ok(Ok(v)) => v,
            Ok(Err(e)) => {
                let _ = thread.join();
                return Err(e);
            }
            Err(_) => {
                shared.stop.store(true, Release);
                return Err("WASAPI não respondeu em 5 s".into());
            }
        };
        let mut audio =
            Audio { shared, thread: Some(thread), core_rate, fps, device_rate: 0, resampler: None, target: 0 };
        audio.configure(rate);
        eprintln!(
            "[corehost] WASAPI: {rate} Hz (core {core_rate:.0} Hz), buffer {buffer} frames, fila alvo {} frames",
            audio.target / 2
        );
        Ok(audio)
    }

    fn configure(&mut self, rate: u32) {
        let buffer = self.shared.buffer_frames.load(Acquire) as usize;
        let per_frame = (rate as f64 / self.fps).ceil() as usize;
        self.target = ((per_frame + buffer) * 2).min(self.shared.ring.capacity() / 2);
        self.resampler = ((rate as f64 - self.core_rate).abs() > 0.5).then(|| Resampler::new(self.core_rate, rate as f64));
        self.device_rate = rate;
    }

    pub fn set_playing(&self, playing: bool) {
        self.shared.playing.store(playing, Release);
        if !playing {
            let underruns = self.shared.underruns.swap(0, Relaxed);
            if underruns > 0 {
                eprintln!("[corehost] áudio: {underruns} buffers sem amostra desde o último resume");
            }
        }
    }

    /// Queues interleaved samples (L, R, L, R...) and waits for the queue to drop
    /// to the target. That wait is what keeps the emulation on pace.
    pub fn write(&mut self, samples: &[i16]) {
        let rate = self.shared.rate.load(Acquire);
        if rate == 0 {
            return; // device disappeared and hasn't come back yet
        }
        if rate != self.device_rate {
            self.configure(rate);
        }
        let samples = match self.resampler.as_mut() {
            Some(r) => r.process(samples),
            None => samples,
        };
        let ring = &self.shared.ring;
        let deadline = Instant::now() + WAIT_LIMIT;
        let mut rest = &samples[..samples.len() & !1];
        loop {
            rest = &rest[ring.push(rest)..];
            if rest.is_empty() && ring.len() <= self.target {
                return;
            }
            if Instant::now() > deadline {
                return; // stream stopped: drop instead of stalling emulation
            }
            std::thread::sleep(Duration::from_micros(500));
        }
    }
}

impl Audio {
    /// Queues interleaved samples without waiting (what doesn't fit is dropped). Online play uses this
    /// inside the frame, where the net session is locked, and [`Audio::pace`] outside it: waiting in
    /// there kept the lock for almost the whole frame and the other side's pads piled up behind it.
    pub fn queue(&mut self, samples: &[i16]) {
        let rate = self.shared.rate.load(Acquire);
        if rate == 0 {
            return;
        }
        if rate != self.device_rate {
            self.configure(rate);
        }
        let samples = match self.resampler.as_mut() {
            Some(r) => r.process(samples),
            None => samples,
        };
        self.shared.ring.push(&samples[..samples.len() & !1]);
    }

    /// Waits for the queue to drop to the target: the pace of the emulation.
    pub fn pace(&self) {
        let deadline = Instant::now() + WAIT_LIMIT;
        while self.shared.rate.load(Acquire) != 0 && self.shared.ring.len() > self.target {
            if Instant::now() > deadline {
                return; // stream stopped: don't stall the emulation
            }
            std::thread::sleep(Duration::from_micros(500));
        }
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.shared.stop.store(true, Release);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// A stream open on the default device.
struct Device {
    client: Com<IAudioClientVtbl>,
    render: Com<IAudioRenderClientVtbl>,
    event: HANDLE,
    buffer_frames: u32,
    rate: u32,
    started: bool,
}

fn check(hr: HRESULT, what: &str) -> Result<(), String> {
    if failed(hr) { Err(format!("{what} falhou (HRESULT 0x{:08X})", hr as u32)) } else { Ok(()) }
}

impl Device {
    /// Needs COM initialized on the thread.
    fn open() -> Result<Device, String> {
        // SAFETY: COM calls with valid out pointers; each interface becomes
        // a Com<> right after it's created, which releases the reference on Drop.
        unsafe {
            let mut p: *mut c_void = null_mut();
            check(
                CoCreateInstance(&CLSID_MMDeviceEnumerator, null_mut(), CLSCTX_ALL, &IID_IMMDeviceEnumerator, &mut p),
                "CoCreateInstance(MMDeviceEnumerator)",
            )?;
            let enumerator = Com::<IMMDeviceEnumeratorVtbl>::from_raw(p).ok_or("enumerador nulo")?;
            p = null_mut();
            check(
                (enumerator.vtbl().GetDefaultAudioEndpoint)(enumerator.raw(), E_RENDER, E_CONSOLE, &mut p),
                "GetDefaultAudioEndpoint (sem saída de áudio?)",
            )?;
            let device = Com::<IMMDeviceVtbl>::from_raw(p).ok_or("dispositivo nulo")?;
            p = null_mut();
            check((device.vtbl().Activate)(device.raw(), &IID_IAudioClient, CLSCTX_ALL, null_mut(), &mut p), "Activate")?;
            let client = Com::<IAudioClientVtbl>::from_raw(p).ok_or("IAudioClient nulo")?;

            let mut mix: *mut WAVEFORMATEX = null_mut();
            check((client.vtbl().GetMixFormat)(client.raw(), &mut mix), "GetMixFormat")?;
            let rate = (*mix).nSamplesPerSec;
            CoTaskMemFree(mix.cast());

            let format = WAVEFORMATEX {
                wFormatTag: WAVE_FORMAT_PCM,
                nChannels: 2,
                nSamplesPerSec: rate,
                nAvgBytesPerSec: rate * 4,
                nBlockAlign: 4,
                wBitsPerSample: 16,
                cbSize: 0,
            };
            let flags = AUDCLNT_STREAMFLAGS_EVENTCALLBACK
                | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
                | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
            check(
                (client.vtbl().Initialize)(
                    client.raw(),
                    AUDCLNT_SHAREMODE_SHARED,
                    flags,
                    BUFFER_HNS,
                    0,
                    &format,
                    core::ptr::null(),
                ),
                "IAudioClient::Initialize",
            )?;
            let event = CreateEventW(null_mut(), 0, 0, core::ptr::null());
            if event == 0 {
                return Err("CreateEventW falhou".into());
            }
            let close_event = |e: String| {
                CloseHandle(event);
                e
            };
            check((client.vtbl().SetEventHandle)(client.raw(), event), "SetEventHandle").map_err(close_event)?;
            let mut buffer_frames = 0u32;
            check((client.vtbl().GetBufferSize)(client.raw(), &mut buffer_frames), "GetBufferSize").map_err(close_event)?;
            p = null_mut();
            check((client.vtbl().GetService)(client.raw(), &IID_IAudioRenderClient, &mut p), "GetService(RenderClient)")
                .map_err(close_event)?;
            let render = Com::<IAudioRenderClientVtbl>::from_raw(p).ok_or_else(|| close_event("RenderClient nulo".into()))?;
            Ok(Device { client, render, event, buffer_frames, rate, started: false })
        }
    }

    /// Free space in the WASAPI buffer, in frames.
    fn free(&self) -> Result<u32, HRESULT> {
        let mut padding = 0u32;
        // SAFETY: client initialized; valid out pointer.
        let hr = unsafe { (self.client.vtbl().GetCurrentPadding)(self.client.raw(), &mut padding) };
        if failed(hr) { Err(hr) } else { Ok(self.buffer_frames.saturating_sub(padding)) }
    }

    /// Fills the free space with whatever is in the queue (silence for the rest).
    /// Returns whether samples ran short.
    fn fill(&mut self, ring: Option<&Ring>) -> Result<bool, HRESULT> {
        let free = self.free()?;
        if free == 0 {
            return Ok(false);
        }
        let mut data: *mut u8 = null_mut();
        // SAFETY: asks for `free` frames, which fit in the buffer; WASAPI returns
        // `free * 4` aligned bytes (16-bit stereo).
        unsafe {
            let hr = (self.render.vtbl().GetBuffer)(self.render.raw(), free, &mut data);
            if failed(hr) {
                return Err(hr);
            }
            let out = core::slice::from_raw_parts_mut(data as *mut i16, free as usize * 2);
            let got = ring.map_or(0, |r| r.pop(out));
            out[got..].fill(0);
            let flags = if got == 0 { AUDCLNT_BUFFERFLAGS_SILENT } else { 0 };
            let hr = (self.render.vtbl().ReleaseBuffer)(self.render.raw(), free, flags);
            if failed(hr) {
                return Err(hr);
            }
            Ok(got < out.len())
        }
    }

    fn set_started(&mut self, on: bool) {
        if on == self.started {
            return;
        }
        // SAFETY: client initialized.
        unsafe {
            if on {
                (self.client.vtbl().Start)(self.client.raw());
            } else {
                (self.client.vtbl().Stop)(self.client.raw());
            }
        }
        self.started = on;
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        self.set_started(false);
        // SAFETY: event created in open; the client has already stopped signaling.
        unsafe { CloseHandle(self.event) };
    }
}

/// Initializes COM on the current thread (MTA) and undoes it on Drop.
struct ComInit(bool);

impl ComInit {
    fn new() -> ComInit {
        // SAFETY: no pointers.
        let hr = unsafe { CoInitializeEx(null_mut(), COINIT_MULTITHREADED) };
        ComInit(!failed(hr))
    }
}

impl Drop for ComInit {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: paired with the CoInitializeEx that succeeded.
            unsafe { CoUninitialize() };
        }
    }
}

fn audio_thread(shared: Arc<Shared>, ready: mpsc::Sender<Result<(u32, u32), String>>) {
    let _com = ComInit::new();
    // MMCSS audio priority (the same one media players use). Optional.
    let mut task = 0u32;
    // SAFETY: null-terminated string; the handle is reverted at the end.
    let mmcss = unsafe { AvSetMmThreadCharacteristicsW(wide("Pro Audio").as_ptr(), &mut task) };

    let mut device = match Device::open() {
        Ok(d) => d,
        Err(e) => {
            let _ = ready.send(Err(e));
            return;
        }
    };
    shared.buffer_frames.store(device.buffer_frames, Release);
    shared.rate.store(device.rate, Release);
    let _ = ready.send(Ok((device.rate, device.buffer_frames)));
    let _ = device.fill(None); // initial silence: avoids a pop on Start

    let mut current = Some(device);
    while !shared.stop.load(Acquire) {
        let Some(dev) = current.as_mut() else {
            // Device disappeared (headphones unplugged, output switched): try again.
            std::thread::sleep(Duration::from_millis(250));
            if let Ok(mut d) = Device::open() {
                eprintln!("[corehost] áudio reaberto: {} Hz", d.rate);
                shared.buffer_frames.store(d.buffer_frames, Release);
                shared.rate.store(d.rate, Release);
                let _ = d.fill(None);
                current = Some(d);
            }
            continue;
        };
        let want = shared.playing.load(Acquire);
        dev.set_started(want);
        if !want {
            std::thread::sleep(Duration::from_millis(10));
            continue;
        }
        // SAFETY: event valid as long as the Device exists.
        unsafe { WaitForSingleObject(dev.event, 100) };
        match dev.fill(Some(&shared.ring)) {
            Ok(true) => {
                shared.underruns.fetch_add(1, Relaxed);
            }
            Ok(false) => {}
            Err(hr) => {
                if hr == AUDCLNT_E_DEVICE_INVALIDATED {
                    eprintln!("[corehost] saída de áudio mudou, reabrindo");
                } else {
                    eprintln!("[corehost] erro no WASAPI (HRESULT 0x{:08X}), reabrindo", hr as u32);
                }
                shared.rate.store(0, Release);
                current = None;
            }
        }
    }
    drop(current);
    if mmcss != 0 {
        // SAFETY: handle returned by AvSetMmThreadCharacteristicsW.
        unsafe { AvRevertMmThreadCharacteristics(mmcss) };
    }
}

/// Opens the default device and sets up the stream as in the real session, but
/// **without** `Start`: nothing plays. Writes silence into the buffer to exercise
/// GetBuffer/ReleaseBuffer. Useful for testing WASAPI without making noise.
pub fn probe() -> Result<String, String> {
    let _com = ComInit::new();
    let mut device = Device::open()?;
    let filled = device.free().map_err(|hr| format!("GetCurrentPadding: 0x{:08X}", hr as u32))?;
    device.fill(None).map_err(|hr| format!("GetBuffer/ReleaseBuffer: 0x{:08X}", hr as u32))?;
    let after = device.free().map_err(|hr| format!("GetCurrentPadding: 0x{:08X}", hr as u32))?;
    Ok(format!(
        "WASAPI ok: {} Hz, 16 bits estéreo (AUTOCONVERTPCM), buffer {} frames, {} frames de silêncio no buffer; stream não iniciado",
        device.rate,
        device.buffer_frames,
        filled - after
    ))
}
