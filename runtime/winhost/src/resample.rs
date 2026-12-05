// SPDX-License-Identifier: MIT
//! Cópia de `runtime/retro/src/resample.rs`, que outra frente está mexendo agora.
//! TODO: unificar quando o adaptador Android e o do Windows dividirem a
//! sessão libretro (provavelmente num crate comum).
//!
//! Conversão de taxa de amostragem, estéreo, 16 bits.
//!
//! Cores usam taxas que o hardware não tem (o GBA, por exemplo, sai a 32768 ou
//! 65536 Hz), e a saída de áudio trabalha na taxa do dispositivo (o mix
//! format do WASAPI). Interpolação linear: barata e sem atraso, boa o
//! bastante pra som de console 8/16/32 bits. Dá pra trocar por sinc se fizer falta.

pub struct Resampler {
    /// Quantos frames de entrada andamos por frame de saída.
    step: f64,
    /// Posição do próximo frame de saída, contada a partir de `prev` (índice 0).
    pos: f64,
    /// Último frame da chamada anterior, pra interpolar na emenda.
    prev: [i16; 2],
    out: Vec<i16>,
}

impl Resampler {
    pub fn new(in_rate: f64, out_rate: f64) -> Resampler {
        Resampler { step: in_rate / out_rate, pos: 1.0, prev: [0; 2], out: Vec::new() }
    }

    /// Converte amostras intercaladas (L, R, L, R...). O resultado vale até a
    /// próxima chamada.
    pub fn process(&mut self, input: &[i16]) -> &[i16] {
        self.out.clear();
        let n = input.len() / 2;
        if n == 0 {
            return &self.out;
        }
        // Frame i da sequência [prev, input...].
        let frame = |i: usize| if i == 0 { self.prev } else { [input[2 * i - 2], input[2 * i - 1]] };
        self.out.reserve(((n as f64 / self.step) as usize + 2) * 2);
        while self.pos < n as f64 {
            let i = self.pos as usize;
            let t = self.pos - i as f64;
            let (a, b) = (frame(i), frame(i + 1));
            for c in 0..2 {
                self.out.push((a[c] as f64 + (b[c] as f64 - a[c] as f64) * t).round() as i16);
            }
            self.pos += self.step;
        }
        self.pos -= n as f64;
        self.prev = frame(n);
        &self.out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_rate_passes_samples_through() {
        // O último frame de cada bloco só sai na chamada seguinte (precisa do
        // vizinho pra interpolar), então a saída atrasa um frame.
        let mut r = Resampler::new(48000.0, 48000.0);
        let all: Vec<i16> = (0..40).collect();
        let mut out = r.process(&all[..20]).to_vec();
        out.extend_from_slice(r.process(&all[20..]));
        assert_eq!(out, &all[..38]);
    }

    #[test]
    fn output_length_follows_the_ratio_across_calls() {
        // 65536 -> 48000 em blocos do tamanho de um frame de vídeo do GBA.
        let mut r = Resampler::new(65536.0, 48000.0);
        let block = vec![0i16; 1097 * 2];
        let total: usize = (0..600).map(|_| r.process(&block).len() / 2).sum();
        let expected = 600.0 * 1097.0 * 48000.0 / 65536.0;
        assert!((total as f64 - expected).abs() <= 1.0, "{total} vs {expected}");
    }

    #[test]
    fn interpolates_between_frames() {
        // Dobrar a taxa insere o ponto médio entre frames vizinhos.
        let mut r = Resampler::new(1.0, 2.0);
        r.process(&[0, 0]);
        assert_eq!(r.process(&[100, -100]), &[0, 0, 50, -50]);
        assert_eq!(r.process(&[100, -100]), &[100, -100, 100, -100]);
    }
}
