// SPDX-License-Identifier: MIT
//! Voltar no tempo: uma fita com os estados recentes do jogo.
//!
//! Guardar o estado inteiro a cada frame não cabe (300 KB de um SNES são 18
//! MB por segundo). Como de um frame pro outro quase toda a memória fica
//! igual, a fita guarda o último estado inteiro e, pra trás, só a diferença
//! de cada um pro seguinte: o XOR dos dois, com as sequências de zeros
//! contadas em vez de escritas. Voltar um passo aplica a diferença no estado
//! atual e tira ela da fita. Quando a fita passa do orçamento, as diferenças
//! mais antigas saem. É o esquema do RetroArch.

use std::collections::VecDeque;

/// De quantos em quantos frames guardar, pelo tamanho do estado: estado
/// grande custa mais pra serializar e comparar. None: grande demais (PS2,
/// GameCube), a fita fica desligada.
pub fn interval_for(size: usize) -> Option<u32> {
    match size {
        0 => None,
        s if s <= 1 << 20 => Some(1),
        s if s <= 4 << 20 => Some(2),
        s if s <= 16 << 20 => Some(4),
        _ => None,
    }
}

pub struct Rewind {
    /// O último estado guardado, inteiro.
    current: Vec<u8>,
    /// Cada uma refaz o estado anterior a partir do seguinte; a mais nova no fim.
    deltas: VecDeque<Vec<u8>>,
    bytes: usize,
    budget: usize,
}

impl Rewind {
    pub fn new(budget: usize) -> Rewind {
        Rewind { current: Vec::new(), deltas: VecDeque::new(), bytes: 0, budget }
    }

    /// Passos que dá pra voltar.
    pub fn len(&self) -> usize {
        self.deltas.len()
    }

    pub fn is_empty(&self) -> bool {
        self.deltas.is_empty()
    }

    /// Bytes das diferenças guardadas.
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// Esvazia a fita (jogo novo).
    pub fn clear(&mut self) {
        self.current.clear();
        self.deltas.clear();
        self.bytes = 0;
    }

    /// Guarda um estado novo (o do frame que acabou de rodar).
    pub fn push(&mut self, state: &[u8]) {
        if !self.current.is_empty() && self.current.len() == state.len() {
            let delta = encode(&self.current, state);
            self.bytes += delta.len();
            self.deltas.push_back(delta);
            while self.bytes > self.budget {
                match self.deltas.pop_front() {
                    Some(old) => self.bytes -= old.len(),
                    None => break,
                }
            }
        } else {
            // Primeiro estado, ou o core mudou de tamanho: a fita recomeça.
            self.deltas.clear();
            self.bytes = 0;
        }
        self.current.clear();
        self.current.extend_from_slice(state);
    }

    /// Volta um passo: o estado anterior, pra carregar no core. None no começo da fita.
    pub fn step_back(&mut self) -> Option<&[u8]> {
        let delta = self.deltas.pop_back()?;
        self.bytes -= delta.len();
        apply(&mut self.current, &delta);
        Some(&self.current)
    }
}

/// Diferença de `a` pra `b` (mesmo tamanho): sequência de (zeros, n, n bytes
/// do XOR), com os números em varint. Aplicada em `b`, dá `a`.
fn encode(a: &[u8], b: &[u8]) -> Vec<u8> {
    /// Iguais seguidos que ainda entram no literal: cada token custa uns bytes.
    const GAP: usize = 8;
    let mut out = Vec::new();
    let n = a.len().min(b.len());
    let mut i = 0;
    loop {
        let start = i;
        while i < n && a[i] == b[i] {
            i += 1;
        }
        if i == n {
            break;
        }
        let lit = i;
        // Fim do último byte diferente (exclusivo).
        let mut end = i;
        while i < n {
            if a[i] != b[i] {
                i += 1;
                end = i;
            } else if i - end >= GAP {
                break;
            } else {
                i += 1;
            }
        }
        i = end;
        varint(&mut out, lit - start);
        varint(&mut out, end - lit);
        out.extend(a[lit..end].iter().zip(&b[lit..end]).map(|(x, y)| x ^ y));
    }
    out
}

/// Aplica uma diferença de [encode] (XOR no lugar).
fn apply(state: &mut [u8], delta: &[u8]) {
    let (mut pos, mut d) = (0usize, 0usize);
    while d < delta.len() {
        let (zeros, used) = read_varint(&delta[d..]);
        d += used;
        let (len, used) = read_varint(&delta[d..]);
        d += used;
        pos = pos.saturating_add(zeros);
        let lit = &delta[d.min(delta.len())..d.saturating_add(len).min(delta.len())];
        let end = pos.saturating_add(lit.len()).min(state.len());
        for (s, x) in state[pos.min(end)..end].iter_mut().zip(lit) {
            *s ^= x;
        }
        d = d.saturating_add(len);
        pos = pos.saturating_add(len);
    }
}

fn varint(out: &mut Vec<u8>, mut v: usize) {
    while v >= 0x80 {
        out.push((v as u8) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

fn read_varint(b: &[u8]) -> (usize, usize) {
    let mut v = 0usize;
    for (i, &byte) in b.iter().enumerate().take(10) {
        v |= ((byte & 0x7F) as usize) << (7 * i);
        if byte & 0x80 == 0 {
            return (v, i + 1);
        }
    }
    (v, b.len().min(10))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(seed: u8, len: usize) -> Vec<u8> {
        (0..len).map(|i| if i % 97 == 0 { seed.wrapping_add(i as u8) } else { (i / 7) as u8 }).collect()
    }

    #[test]
    fn diferenca_refaz_o_anterior() {
        let a = state(1, 5000);
        let mut b = a.clone();
        b[0] ^= 1;
        b[10] = 99;
        b[11] = 98;
        b[4999] = 7;
        let d = encode(&a, &b);
        assert!(d.len() < 40, "pouca mudança, diferença pequena: {}", d.len());
        let mut x = b.clone();
        apply(&mut x, &d);
        assert_eq!(x, a);
        // Iguais: diferença vazia.
        assert!(encode(&a, &a).is_empty());
    }

    #[test]
    fn diferenca_de_estados_todos_diferentes() {
        let a: Vec<u8> = (0..300).map(|i| i as u8).collect();
        let b: Vec<u8> = (0..300).map(|i| !(i as u8)).collect();
        let mut x = b.clone();
        apply(&mut x, &encode(&a, &b));
        assert_eq!(x, a);
    }

    #[test]
    fn fita_volta_na_ordem() {
        let mut r = Rewind::new(1 << 20);
        let states: Vec<Vec<u8>> = (0..10).map(|k| state(k, 2000)).collect();
        for s in &states {
            r.push(s);
        }
        assert_eq!(r.len(), 9);
        for k in (0..9).rev() {
            assert_eq!(r.step_back().unwrap(), &states[k][..], "passo {k}");
        }
        assert!(r.step_back().is_none());
        assert_eq!(r.bytes(), 0);
    }

    #[test]
    fn orcamento_tira_as_mais_antigas() {
        let mut r = Rewind::new(200);
        for k in 0..100u8 {
            r.push(&state(k, 4000));
        }
        assert!(r.bytes() <= 200);
        assert!(r.len() > 0 && r.len() < 99);
        let kept = r.len();
        let mut steps = 0;
        let mut last = Vec::new();
        while let Some(s) = r.step_back() {
            last = s.to_vec();
            steps += 1;
        }
        assert_eq!(steps, kept);
        assert_eq!(last, state(99 - kept as u8, 4000));
    }

    #[test]
    fn tamanho_novo_recomeca() {
        let mut r = Rewind::new(1 << 20);
        r.push(&state(0, 100));
        r.push(&state(1, 100));
        r.push(&state(2, 200));
        assert_eq!(r.len(), 0);
        r.push(&state(3, 200));
        assert_eq!(r.step_back().unwrap(), &state(2, 200)[..]);
    }

    #[test]
    fn intervalo_pelo_tamanho() {
        assert_eq!(interval_for(0), None);
        assert_eq!(interval_for(300 << 10), Some(1));
        assert_eq!(interval_for(3 << 20), Some(2));
        assert_eq!(interval_for(10 << 20), Some(4));
        assert_eq!(interval_for(40 << 20), None);
    }
}
