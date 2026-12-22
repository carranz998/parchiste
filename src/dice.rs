//! The simple dice: a random number from 1 to N, rolled on this machine alone.
//! Games between peers use [`crate::protocol::dice`] instead.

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
mod tests {
    use super::roll_dice;

    #[test]
    fn rolls_every_number_from_1_to_n_and_no_other() {
        for sides in [1, 2, 6, 15] {
            let mut seen = vec![false; sides as usize];
            for _ in 0..2_000 {
                seen[roll_dice(sides) as usize - 1] = true;
            }
            assert!(seen.iter().all(|&s| s), "{sides} sides: {seen:?}");
        }
    }

    #[test]
    fn extreme_sides_do_not_panic() {
        assert_eq!(roll_dice(0), 1);
        assert!(roll_dice(u32::MAX) >= 1);
    }
}
