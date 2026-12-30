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
