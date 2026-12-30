use super::*;

#[test]
fn pawns_sharing_a_square_stay_inside_it_and_do_not_overlap() {
    for sharing in 1..=60 {
        let spots: Vec<_> = (0..sharing).map(|i| place_in_cell(i, sharing)).collect();
        for (i, a) in spots.iter().enumerate() {
            for v in [a.0, a.1] {
                assert!(v - a.2 >= 0.0 && v + a.2 <= 1.0, "{sharing} pawns");
            }
            for b in &spots[..i] {
                assert!((a.0 - b.0).hypot(a.1 - b.1) >= a.2 + b.2, "{sharing} pawns");
            }
        }
    }
}
