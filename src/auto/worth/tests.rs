use super::*;

fn on_track(player: usize, cell: usize, walked: usize) -> PawnOutlook {
    PawnOutlook {
        player,
        points: 0,
        has_key: false,
        exposed: true,
        place: Place::Track { cell, walked },
    }
}

/// A match of two players, with nothing else to do in the turn.
fn with(pawns: Vec<PawnOutlook>) -> Outlook {
    Outlook {
        winner: None,
        turn: 0,
        pawns,
        effects: Vec::new(),
        markers: Vec::new(),
        squares_due: 0,
        rolls_due: 0,
        plays_again: false,
        lap: 34,
        ring: 34,
        key_points: LEAST_KEY,
    }
}

#[test]
fn winning_is_worth_more_than_anything() {
    let mut won = with(Vec::new());
    won.winner = Some(0);
    let far = with(vec![on_track(0, 30, 30); 8]);
    assert!(worth(&won, 0) > worth(&far, 0));
    assert!(worth(&won, 1) < -worth(&far, 0));
}

#[test]
fn a_foe_close_behind_is_a_danger_unless_the_pawn_is_covered() {
    let with_foe = |cell, exposed| {
        let mut pawn = on_track(0, 2, 20);
        pawn.exposed = exposed;
        // So that only the first pawn can be in danger.
        let mut foe = on_track(1, cell, 10);
        foe.exposed = false;
        worth(&with(vec![pawn, foe]), 0)
    };
    // The ring goes on from square 33 to 0.
    let (behind, ahead) = (32, 6);
    assert!(with_foe(behind, true) < with_foe(ahead, true));
    assert_eq!(with_foe(behind, false), with_foe(ahead, false));
}

#[test]
fn the_key_is_worth_more_near_the_gate() {
    let gain = |walked| {
        let pawn = on_track(0, 0, walked);
        let mut carrier = pawn.clone();
        carrier.has_key = true;
        worth(&with(vec![carrier]), 0) - worth(&with(vec![pawn]), 0)
    };
    assert!(gain(30) > gain(3));
}
