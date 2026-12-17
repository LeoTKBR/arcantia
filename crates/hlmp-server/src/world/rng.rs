//! Gerador pseudoaleatório determinístico (SplitMix64) para o mundo: dano sorteado, saque,
//! espalhar entidades no spawn, clima. Sem dependência nova e reproduzível nos testes (mesma
//! semente ⇒ mesma sequência). **Não** é criptográfico: tokens e chaves usam `getrandom`.

/// SplitMix64 (Steele, Lea e Flood, 2014).
#[derive(Debug, Clone)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// Semente a partir do relógio (cada execução do servidor sorteia diferente).
    pub fn from_time() -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15);
        Self::new(nanos ^ u64::from(std::process::id()).rotate_left(32))
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Número em `[0, 1)`.
    pub fn next_f32(&mut self) -> f32 {
        // 24 bits de mantissa: todos os valores são exatos em f32.
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Número em `[min, max]` (`max < min` devolve `min`).
    pub fn range_f32(&mut self, min: f32, max: f32) -> f32 {
        if max <= min {
            return min;
        }
        min + (max - min) * self.next_f32()
    }

    /// Inteiro em `[min, max]`, inclusive (`max < min` devolve `min`).
    pub fn range_u32(&mut self, min: u32, max: u32) -> u32 {
        if max <= min {
            return min;
        }
        let span = u64::from(max - min) + 1;
        min + (self.next_u64() % span) as u32
    }

    /// Índice em `[0, n)`; `n = 0` devolve 0.
    pub fn below(&mut self, n: u64) -> u64 {
        if n == 0 { 0 } else { self.next_u64() % n }
    }

    /// `true` com probabilidade `p` (0 a 1).
    pub fn chance(&mut self, p: f32) -> bool {
        p >= 1.0 || (p > 0.0 && self.next_f32() < p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_and_in_range() {
        let (mut a, mut b) = (Rng::new(42), Rng::new(42));
        for _ in 0..1000 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
        let mut r = Rng::new(7);
        for _ in 0..10_000 {
            let f = r.next_f32();
            assert!((0.0..1.0).contains(&f));
            let x = r.range_f32(10.0, 20.0);
            assert!((10.0..=20.0).contains(&x));
            let n = r.range_u32(1, 3);
            assert!((1..=3).contains(&n));
            assert!(r.below(5) < 5);
        }
        assert_eq!(r.range_u32(5, 5), 5);
        assert_eq!(r.range_u32(9, 2), 9);
        assert_eq!(r.below(0), 0);
    }

    #[test]
    fn chance_extremes_and_distribution() {
        let mut r = Rng::new(1);
        assert!((0..100).all(|_| r.chance(1.0)));
        assert!((0..100).all(|_| !r.chance(0.0)));
        let hits = (0..10_000).filter(|_| r.chance(0.25)).count();
        assert!((2_200..2_800).contains(&hits), "{hits}");
        // Todos os valores de 1..=3 aparecem.
        let mut seen = [false; 3];
        for _ in 0..100 {
            seen[(r.range_u32(1, 3) - 1) as usize] = true;
        }
        assert!(seen.iter().all(|&s| s));
    }
}
