//! The path of a pawn: laps of the ring, then its owner's hallway.
//!
//! A pawn's progress is the steps from its start square: up to
//! [`Board::entry_steps`] it is on the track, past that in its hallway.

use super::Board;

impl Board {
    pub fn player_count(&self) -> usize {
        self.player_count
    }

    /// Pawns of each player.
    pub fn pawn_count(&self) -> usize {
        self.pawn_count
    }

    /// Length of a player's home, the wide cell left of their row, in squares:
    /// one for each of their pawns.
    pub fn home_length(&self) -> usize {
        self.pawn_count
    }

    /// L: squares of the track in each row.
    pub fn track_length(&self) -> usize {
        self.track_length
    }

    /// G: steps from the entry to the goal.
    pub fn steps_to_goal(&self) -> usize {
        self.steps_to_goal
    }

    /// Columns of the safe squares, the same on every row, ascending.
    pub fn safe_offsets(&self) -> &[usize] {
        &self.safe_offsets
    }

    /// Column of the start square, the same on every row.
    pub fn start_offset(&self) -> usize {
        self.start_offset
    }

    /// Squares of the track, all rows together.
    pub fn ring_length(&self) -> usize {
        self.player_count * self.track_length
    }

    /// Steps from a player's start to their goal: T + (L − 1 − start) + G. A
    /// pawn enters its hallway only after a full lap, even if it starts before
    /// the entry.
    pub fn trip_length(&self) -> usize {
        self.entry_steps() + self.steps_to_goal
    }

    /// Steps from the start to the entry, where the hallway begins.
    pub fn entry_steps(&self) -> usize {
        self.ring_length() + (self.track_length - 1 - self.start_offset)
    }

    /// The square a player's pawn is on after `progress` steps, as (column,
    /// row) of the drawing, or `None` past the goal.
    pub fn cell_at(&self, player: usize, progress: usize) -> Option<(usize, usize)> {
        let l = self.track_length;
        if let Some(square) = self.track_index(player, progress) {
            Some((square % l, square / l))
        } else if progress <= self.trip_length() {
            Some((l - 1 + progress - self.entry_steps(), player))
        } else {
            None
        }
    }

    /// The (column, row) of a square of the track, by its
    /// [`Board::track_index`].
    pub fn track_square(&self, track_index: usize) -> (usize, usize) {
        (
            track_index % self.track_length,
            track_index / self.track_length,
        )
    }

    /// The progress of a pawn after `steps` more, or `None` if it would go past
    /// the goal. At the entry, a pawn that holds the key goes into its hallway;
    /// any other starts another lap.
    pub fn advance(&self, progress: usize, steps: usize, has_key: bool) -> Option<usize> {
        let (entry, ring) = (self.entry_steps(), self.ring_length());
        let end = progress.checked_add(steps)?;
        if progress > entry || has_key {
            (end <= self.trip_length()).then_some(end)
        } else if end <= entry {
            Some(end)
        } else {
            // The same squares, counted so that the entry comes up again.
            Some(entry - ring + 1 + (end - entry - 1) % ring)
        }
    }

    /// The place of a pawn along the ring, in the direction of play, or `None`
    /// in its hallway.
    pub fn track_index(&self, player: usize, progress: usize) -> Option<usize> {
        (progress <= self.entry_steps()).then(|| {
            (player * self.track_length + self.start_offset + progress) % self.ring_length()
        })
    }

    /// true for a safe square of the track, by its [`Board::track_index`].
    pub fn is_safe(&self, track_index: usize) -> bool {
        let column = track_index % self.track_length;
        self.safe_offsets.binary_search(&column).is_ok()
    }
}
