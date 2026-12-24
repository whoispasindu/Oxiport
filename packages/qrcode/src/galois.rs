//! Reed-Solomon error correction in the field with 256 elements.

const fn exponents() -> [u8; 256] {
    let mut table = [0; 256];
    let mut value: u16 = 1;
    let mut i = 0;
    while i < 256 {
        table[i] = value as u8;
        value <<= 1;
        if value > 255 {
            value ^= 0x11d;
        }
        i += 1;
    }
    table
}

const fn logarithms() -> [u8; 256] {
    let powers = exponents();
    let mut table = [0; 256];
    let mut i = 0;
    while i < 255 {
        table[powers[i] as usize] = i as u8;
        i += 1;
    }
    table
}

static EXP: [u8; 256] = exponents();
static LOG: [u8; 256] = logarithms();

fn power(exponent: usize) -> u8 {
    EXP.get(exponent % 255).copied().unwrap_or(0)
}

fn log(value: u8) -> usize {
    LOG.get(usize::from(value)).copied().map_or(0, usize::from)
}

/// The logarithms of the generator polynomial for this many bytes, without its first coefficient, which is 1.
pub fn generator(count: usize) -> Vec<usize> {
    let mut poly = vec![1u8];
    for i in 0..count {
        let mut next = poly.clone();
        next.push(0);
        for (slot, &item) in next.iter_mut().skip(1).zip(&poly) {
            *slot ^= power(log(item) + i);
        }
        poly = next;
    }
    poly.iter().skip(1).map(|&item| log(item)).collect()
}

/// The error correction bytes for one block of data.
pub fn remainder(data: &[u8], generator: &[usize]) -> Vec<u8> {
    let mut rest = vec![0u8; generator.len()];
    for &byte in data {
        let lead = byte ^ rest.first().copied().unwrap_or(0);
        rest.rotate_left(1);
        if let Some(last) = rest.last_mut() {
            *last = 0;
        }
        if lead != 0 {
            let shift = log(lead);
            for (slot, &item) in rest.iter_mut().zip(generator) {
                *slot ^= power(item + shift);
            }
        }
    }
    rest
}
