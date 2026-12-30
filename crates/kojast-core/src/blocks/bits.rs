//! Rows of bits in 64-bit words. Bits after the last one in use are zero.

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

#[cfg(test)]
mod tests {
    use super::super::random::Random;
    use super::*;

    fn packed(bits: &[bool]) -> Vec<u64> {
        let mut words = vec![0; bits.len().div_ceil(64)];
        for (at, _) in bits.iter().enumerate().filter(|(_, bit)| **bit) {
            set(&mut words, at);
        }
        words
    }

    /// Against the plain way, with a `bool` for each bit, at every shift within a word.
    #[test]
    fn bits_agree_with_a_list_of_bools() {
        let mut random = Random(7);
        for _ in 0..3000 {
            let mut some = |most: usize| -> Vec<bool> {
                let count = random.below(most);
                (0..count).map(|_| random.once_in(2)).collect()
            };
            let (mut first, more) = (some(200), some(300));
            let from = random.below(more.len() + 1);
            let count = random.below(more.len() - from + 1);
            let mut bits = packed(&first);
            append(&mut bits, first.len(), &packed(&more), from, count);
            first.extend(&more[from..from + count]);
            assert_eq!(bits, packed(&first));

            let set: Vec<usize> = (0..first.len()).filter(|at| first[*at]).collect();
            assert_eq!(each(&bits).collect::<Vec<_>>(), set);
            assert_eq!(super::count(&bits), set.len());
            assert!((0..first.len()).all(|at| is_set(&bits, at) == first[at]));
        }
    }

    #[test]
    fn a_range_is_cut_out_of_words() {
        for (from, to) in [
            (0, 0),
            (0, 1),
            (3, 64),
            (63, 65),
            (64, 128),
            (70, 130),
            (9, 9),
        ] {
            for at in 0..192 {
                let is_in = within(at / 64, from, to) >> (at % 64) & 1 == 1;
                assert_eq!(is_in, (from..to).contains(&at), "{at} in {from}..{to}");
            }
        }
    }
}
