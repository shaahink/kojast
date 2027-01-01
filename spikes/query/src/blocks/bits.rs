//! Rows of bits in 64-bit words. Bits after the last one in use are zero.

// Copied from `crates/kojast-core/src/blocks` at e3a3da4, without its tests.

/// 64 bits from bit `from` on; those after the end are zero.
fn word(bits: &[u64], from: usize) -> u64 {
    let (at, shift) = (from / 64, from % 64);
    let low = bits.get(at).map_or(0, |word| word >> shift);
    let high = bits.get(at + 1).copied().unwrap_or(0);
    if shift == 0 {
        low
    } else {
        low | high << (64 - shift)
    }
}

/// The lowest `count` bits; all of them from 64 on.
fn lowest(count: usize) -> u64 {
    if count < 64 {
        (1 << count) - 1
    } else {
        u64::MAX
    }
}

/// Puts `more_count` bits of `more`, from its bit `from` on, behind the first `count` of
/// `bits`.
pub fn append(bits: &mut Vec<u64>, count: usize, more: &[u64], from: usize, more_count: usize) {
    bits.resize((count + more_count).div_ceil(64), 0);
    for done in (0..more_count).step_by(64) {
        let new = word(more, from + done) & lowest(more_count - done);
        let (at, shift) = ((count + done) / 64, count % 64);
        bits[at] |= new << shift;
        // What does not fit goes into the next word, which is there if anything is left.
        let over = if shift == 0 { 0 } else { new >> (64 - shift) };
        if over != 0 {
            bits[at + 1] |= over;
        }
    }
}

pub fn is_set(bits: &[u64], at: usize) -> bool {
    bits[at / 64] >> (at % 64) & 1 == 1
}

pub fn set(bits: &mut [u64], at: usize) {
    bits[at / 64] |= 1 << (at % 64);
}

/// The bits of the word with the number `word` that are in `from..to`.
pub fn within(word: usize, from: usize, to: usize) -> u64 {
    lowest(to.saturating_sub(word * 64)) & !lowest(from.saturating_sub(word * 64))
}

pub fn count(bits: &[u64]) -> usize {
    bits.iter().map(|word| word.count_ones() as usize).sum()
}

/// The places of the bits that are set, in order.
pub fn each(bits: &[u64]) -> impl Iterator<Item = usize> {
    bits.iter().enumerate().flat_map(|(i, word)| {
        let mut rest = *word;
        std::iter::from_fn(move || {
            let at = rest.trailing_zeros() as usize;
            (rest != 0).then(|| {
                rest &= rest - 1;
                i * 64 + at
            })
        })
    })
}
