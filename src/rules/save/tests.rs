use super::super::ask::Todo;
use super::super::test_support::{any_ability, board_for, step, Luck};
use super::*;

/// Matches with random abilities go on in the same way when they are saved
/// and resumed before every step, with any question or effect in progress.
#[test]
fn a_match_resumed_at_every_step_goes_on_the_same() {
    let text = |g: &Match| serde_json::to_string(g).unwrap();
    let mut asked = 0;
    for seed in 0..150 {
        let mut g = Match::new(board_for(3, 4));
        let mut luck = Luck::new(seed);
        for who in g.all_pawns().collect::<Vec<_>>() {
            let ability = any_ability(&mut luck);
            g.abilities.set_kit(who, vec![ability]);
        }
        g.go(Todo::Start, &mut || 3);
        let mut twin = g.clone();
        let mut lucks = [Luck::new(seed + 500), Luck::new(seed + 900)];
        let mut twin_lucks = [Luck::new(seed + 500), Luck::new(seed + 900)];
        for _ in 0..200 {
            asked += usize::from(g.asking().is_some());
            let board = Arc::clone(&g.board);
            twin = serde_json::from_str::<Match>(&text(&twin))
                .unwrap()
                .placed_on(board);
            let [luck, die] = &mut lucks;
            let more = step(&mut g, luck, die);
            let [luck, die] = &mut twin_lucks;
            assert_eq!(step(&mut twin, luck, die), more);
            assert_eq!(text(&twin), text(&g), "seed {seed}");
            assert_eq!(twin.message(), g.message());
            g.take_walks();
            twin.take_walks();
            if !more {
                break;
            }
        }
    }
    assert!(asked > 100, "only {asked} questions");
}
