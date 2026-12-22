//! The path of a pawn: one lap of the ring, then its owner's hallway.

use super::Board;

impl Board {
    pub fn player_count(&self) -> usize {
        self.player_count
    }

    /// Steps from a player's start to their goal: T + (L − 1 − start) + G. A
    /// pawn enters its hallway only after a full lap, even if it starts before
    /// the entry.
    pub fn trip_length(&self) -> usize {
        self.track_steps() + self.steps_to_goal
    }

    /// Steps from the start to the entry, where the hallway begins.
    fn track_steps(&self) -> usize {
        self.player_count * self.track_length + (self.track_length - 1 - self.start_offset)
    }

    /// The square a player's pawn is on after `progress` steps, as (column,
    /// row) of the drawing, or `None` past the goal.
    pub fn cell_at(&self, player: usize, progress: usize) -> Option<(usize, usize)> {
        let (n, l) = (self.player_count, self.track_length);
        if progress <= self.track_steps() {
            let square = (player * l + self.start_offset + progress) % (n * l);
            Some((square % l, square / l))
        } else if progress <= self.trip_length() {
            Some((l - 1 + progress - self.track_steps(), player))
        } else {
            None
        }
    }
}
