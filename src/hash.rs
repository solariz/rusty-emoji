//! A small hash that gives the same value on every start, unlike the one in the standard library.

/// FNV-1a, 64 bit
pub const fn hash(bytes: &[u8]) -> u64 {
    let mut value: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        value = (value ^ bytes[i] as u64).wrapping_mul(0x0000_0100_0000_01b3);
        i += 1;
    }
    value
}
