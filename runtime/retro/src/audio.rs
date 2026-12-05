// SPDX-License-Identifier: MIT
//! Saída de áudio por AAudio, no próprio processo do core.
//!
//! O AAudio puxa as amostras por callback (é o modo que ganha o caminho rápido
//! do mixer, com bursts de poucos milissegundos). A emulação empurra cada
//! frame numa fila e espera quando a fila passa do alvo: é isso que dá o ritmo
//! da emulação (sincronia pelo áudio).

use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering::*};
use std::time::{Duration, Instant};

use crate::android::*;
use crate::resample::Resampler;
use crate::ring::Ring;

/// Estado dividido com o callback (thread de tempo real do AAudio).
struct Shared {
    ring: Ring,
    /// Dispositivo de saída mudou ou sumiu (fone, Bluetooth): reabrir.
    disconnected: AtomicBool,
    /// Callbacks que acharam a fila vazia (estalo audível).
    underruns: AtomicU32,
}

pub struct Audio {
    stream: *mut AAudioStream,
    started: bool,
    core_rate: f64,
    fps: f64,
    /// Só existe quando a taxa do core difere da do aparelho.
    resampler: Option<Resampler>,
    /// Quantas amostras deixar na fila antes de rodar o próximo frame.
    target: usize,
    /// Box: o callback guarda o endereço, que precisa ficar fixo.
    shared: Box<Shared>,
}

// SAFETY: AAudioStream pode ser usado de qualquer thread; o host serializa com Mutex.
unsafe impl Send for Audio {}

/// Tempo máximo que a emulação espera a fila esvaziar (stream travado ou parado).
const WAIT_LIMIT: Duration = Duration::from_millis(100);

unsafe extern "C" fn data_callback(
    _stream: *mut AAudioStream,
    user: *mut c_void,
    data: *mut c_void,
    frames: i32,
) -> i32 {
    // SAFETY: `user` é o Shared do Audio dono do stream, vivo até o close;
    // `data` tem `frames` frames estéreo de i16.
    let (shared, out) = unsafe {
        (&*(user as *const Shared), core::slice::from_raw_parts_mut(data as *mut i16, frames.max(0) as usize * 2))
    };
    let got = shared.ring.pop(out);
    if got < out.len() {
        out[got..].fill(0);
        shared.underruns.fetch_add(1, Relaxed);
    }
    AAUDIO_CALLBACK_RESULT_CONTINUE
}

unsafe extern "C" fn error_callback(_stream: *mut AAudioStream, user: *mut c_void, _error: i32) {
    // SAFETY: idem. Não pode fechar o stream aqui; a emulação reabre.
    unsafe { &*(user as *const Shared) }.disconnected.store(true, Release);
}

impl Audio {
    /// Abre um stream estéreo de 16 bits na taxa nativa do aparelho (a única
    /// que o caminho de baixa latência aceita) e converte a taxa do core.
    pub fn open(core_rate: f64, fps: f64) -> Option<Audio> {
        if core_rate <= 0.0 {
            return None;
        }
        let fps = if fps > 1.0 { fps } else { 60.0 };
        // Fila pra ~4 frames de vídeo a 48 kHz (sobra pra taxas maiores).
        let capacity = ((192_000.0 / fps) as usize * 2).max(8192);
        let shared = Box::new(Shared {
            ring: Ring::new(capacity),
            disconnected: AtomicBool::new(false),
            underruns: AtomicU32::new(0),
        });
        let mut audio = Audio {
            stream: core::ptr::null_mut(),
            started: false,
            core_rate,
            fps,
            resampler: None,
            target: 0,
            shared,
        };
        audio.open_stream().then_some(audio)
    }

    fn open_stream(&mut self) -> bool {
        // SAFETY: builder e stream são criados, checados e liberados aqui; o
        // ponteiro pro Shared vive até Drop, que fecha o stream antes.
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
                log(LOG_WARN, &format!("AAudio não abriu (erro {result})"));
                return false;
            }

            let rate = AAudioStream_getSampleRate(stream);
            let burst = AAudioStream_getFramesPerBurst(stream).max(1);
            // Buffer do AAudio no mínimo seguro (2 bursts); a folga fica na
            // nossa fila, que a emulação mantém em ~1 frame de vídeo.
            let buffer = AAudioStream_setBufferSizeInFrames(stream, burst * 2);
            let per_frame = (rate as f64 / self.fps).ceil() as usize;
            self.target = ((per_frame + burst as usize * 2) * 2).min(self.shared.ring.capacity() / 2);
            self.resampler =
                ((rate as f64 - self.core_rate).abs() > 0.5).then(|| Resampler::new(self.core_rate, rate as f64));
            log(
                LOG_INFO,
                &format!(
                    "AAudio: {rate} Hz (core {:.0} Hz), burst {burst}, buffer {buffer}, fila alvo {} frames",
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
            // SAFETY: stream aberto em open_stream; close espera o callback terminar.
            unsafe { AAudioStream_close(self.stream) };
            self.stream = core::ptr::null_mut();
        }
    }

    pub fn start(&mut self) {
        if !self.started && !self.stream.is_null() {
            // SAFETY: stream válido.
            unsafe { AAudioStream_requestStart(self.stream) };
            self.started = true;
        }
    }

    pub fn pause(&mut self) {
        if self.started && !self.stream.is_null() {
            // SAFETY: idem.
            unsafe { AAudioStream_requestPause(self.stream) };
            self.started = false;
            let underruns = self.shared.underruns.swap(0, Relaxed);
            if underruns > 0 {
                log(LOG_INFO, &format!("áudio: {underruns} callbacks sem amostra desde o último start"));
            }
        }
    }

    /// Enfileira amostras intercaladas (L, R, L, R...) e espera a fila
    /// baixar até o alvo. Essa espera é o que segura a emulação no ritmo.
    pub fn write(&mut self, samples: &[i16]) {
        if self.shared.disconnected.load(Acquire) {
            log(LOG_INFO, "saída de áudio mudou, reabrindo o stream");
            self.close_stream();
            self.started = false;
            if !self.open_stream() {
                return;
            }
        }
        self.start();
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
                return; // stream parado: descarta em vez de travar a emulação
            }
            std::thread::sleep(Duration::from_micros(500));
        }
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.close_stream();
    }
}
