//! The dice: a random number from 1 to N.

/// The dice sides the apps start from.
#[uniffi::export]
pub fn default_dice_sides() -> u32 {
    6
}

/// A random number from 1 to `sides`. A dice with 0 sides counts as 1.
#[uniffi::export]
pub fn roll_dice(sides: u32) -> u32 {
    let mut bytes = [0; 8];
    getrandom::getrandom(&mut bytes).expect("the system random generator failed");
    // 64 random bits against at most 32 bits of sides: the bias is negligible.
    (u64::from_be_bytes(bytes) % u64::from(sides.max(1))) as u32 + 1
}

#[cfg(test)]
mod tests;
