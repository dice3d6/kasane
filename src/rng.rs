//! 乱数（GDR-DEV-007 で `src/fit.rs` から移した。基盤のコードの層: ほかのモジュールを知らない）。
//! 種を混ぜる SplitMix64 の仕上げ `mix`・図形と探索ごとの種 `seed_for`・小さな xorshift64 の `Rng`。外部の crate を使わない
use std::f64::consts::PI;

/// SplitMix64 の仕上げ。種を混ぜるのに使う
pub fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// 図形 n（1 から）・探索 s の乱数の種。`--seed`・n・s だけで決まる（GDR-PERF-001）
pub fn seed_for(seed: u64, n: u64, s: u64) -> u64 {
    let v = mix(mix(mix(seed) ^ n) ^ s);
    if v == 0 { 1 } else { v }
}

/// 上の 53 ビットを 0〜1（1 を含まない）にする（GDR-DEV-010）
pub fn to01(z: u64) -> f64 {
    (z >> 11) as f64 / (1u64 << 53) as f64
}

/// 種と 2 つの番号から 0〜1 を引く（同じ鍵なら同じ値。列を作らずに引ける。GDR-DEV-010）
pub fn hash01(seed: u64, i: u64, k: u64) -> f64 {
    to01(mix(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ mix(i.wrapping_mul(0xD1B5_4A32_D192_ED03) ^ k)))
}

/// xorshift64。外部の crate を使わないための小さな乱数
pub struct Rng(u64);
impl Rng {
    /// 状態をそのまま使う（0 は 1 にする）
    pub fn new(state: u64) -> Self {
        Rng(if state == 0 { 1 } else { state })
    }
    pub(crate) fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    pub(crate) fn f(&mut self) -> f64 {
        to01(self.next())
    }
    pub(crate) fn norm(&mut self) -> f64 {
        let u = self.f().max(1e-12);
        let v = self.f();
        (-2.0 * u.ln()).sqrt() * (2.0 * PI * v).cos()
    }
    /// 0..k の整数
    pub fn n(&mut self, k: u64) -> u64 {
        self.next() % k
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mix_is_splitmix64() {
        // SplitMix64（状態 0）の最初の出力
        assert_eq!(mix(0x9E37_79B9_7F4A_7C15), 0xE220_A839_7B1D_CDAF);
        assert_eq!(seed_for(0, 1, 0), mix(mix(mix(0) ^ 1)));
        assert_ne!(seed_for(1, 1, 0), seed_for(0, 7634, 80));
    }

    /// まとめた関数が、写されていた式とビットまで同じ（GDR-DEV-010）
    #[test]
    fn same_as_copies() {
        for (s, i, k) in [(0u64, 0u64, 0u64), (42, 7, 501), (u64::MAX, 123_456, 9), (0x5EED, 1 << 40, 3)] {
            // effect::rnd・audio::unit の式
            let z = mix(s.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ mix(i.wrapping_mul(0xD1B5_4A32_D192_ED03) ^ k));
            assert_eq!(hash01(s, i, k).to_bits(), ((z >> 11) as f64 / (1u64 << 53) as f64).to_bits());
            // audio::mix64 の式
            let mut w = s ^ i;
            w = (w ^ (w >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            w = (w ^ (w >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            assert_eq!(mix(s ^ i), w ^ (w >> 31));
        }
        assert!(to01(u64::MAX) < 1.0 && to01(0) == 0.0);
    }
}
