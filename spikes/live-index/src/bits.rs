//! Rows of bits in 64-bit words. Bits after the last one in use are zero.

/// 64 bits from bit `from` on.
fn word(bits: &[u64], from: usize) -> u64 {
    let (at, shift) = (from / 64, from % 64);
    let low = bits.get(at).map_or(0, |w| w >> shift);
    let high = bits.get(at + 1).copied().unwrap_or(0);
    if shift == 0 {
        low
    } else {
        low | high << (64 - shift)
    }
}

pub fn copy(bits: &[u64], from: usize, count: usize) -> Vec<u64> {
    let mut out: Vec<u64> = (0..count.div_ceil(64))
        .map(|i| word(bits, from + i * 64))
        .collect();
    if let (Some(last), 1..) = (out.last_mut(), count % 64) {
        *last &= (1 << (count % 64)) - 1;
    }
    out
}

/// Puts the `more_count` bits of `more` behind the first `count` bits of `bits`.
pub fn append(bits: &mut Vec<u64>, count: usize, more: &[u64], more_count: usize) {
    let total = (count + more_count).div_ceil(64);
    bits.reserve_exact(total.saturating_sub(bits.len()));
    bits.resize(total, 0);
    for (i, &w) in more.iter().enumerate() {
        let (at, shift) = ((count + i * 64) / 64, count % 64);
        if w != 0 {
            bits[at] |= w << shift;
            if shift > 0 && at + 1 < total {
                bits[at + 1] |= w >> (64 - shift);
            }
        }
    }
}

pub fn is_set(bits: &[u64], at: usize) -> bool {
    bits[at / 64] >> (at % 64) & 1 == 1
}

pub fn set(bits: &mut [u64], at: usize) {
    bits[at / 64] |= 1 << (at % 64);
}

/// Clears every bit outside `from..to`.
pub fn keep(bits: &mut [u64], from: usize, to: usize) {
    for (i, w) in bits.iter_mut().enumerate() {
        let below = |end: usize| match end.saturating_sub(i * 64) {
            n @ 0..64 => (1u64 << n) - 1,
            _ => u64::MAX,
        };
        *w &= below(to) & !below(from);
    }
}

pub fn count(bits: &[u64]) -> usize {
    bits.iter().map(|w| w.count_ones() as usize).sum()
}

pub fn each(bits: &[u64]) -> impl Iterator<Item = usize> {
    bits.iter().enumerate().flat_map(|(i, &w)| {
        let mut rest = w;
        std::iter::from_fn(move || {
            let at = rest.trailing_zeros() as usize;
            (rest != 0).then(|| {
                rest &= rest - 1;
                i * 64 + at
            })
        })
    })
}
