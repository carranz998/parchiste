//! Path helpers: positions, distances, and grid mapping.

use super::{Board, Position};

impl Board {
    /// The track square after `index`: the next column, or column 0 of the
    /// next row, or row 0 after the last row.
    pub fn next_track(&self, index: usize) -> usize {
        (index + 1) % self.total_track_squares()
    }

    pub fn is_safe(&self, index: usize) -> bool {
        self.track.get(index).is_some_and(|s| s.safe)
    }

    /// Steps from a player's start to their goal: T + (L − 1 − startOffset) + G.
    /// A start before the entry assumes the rule "enter only after a full lap".
    pub fn trip_length(&self) -> usize {
        self.track_squares_walked() + self.steps_to_goal
    }

    fn track_squares_walked(&self) -> usize {
        self.total_track_squares() + (self.track_length - 1 - self.start_offset)
    }

    /// Where a player's piece stands after `progress` steps from its start,
    /// or `None` past the goal or for an unknown player.
    pub fn position_at(&self, player: usize, progress: usize) -> Option<Position> {
        let p = self.players.get(player)?;
        let walked = self.track_squares_walked();
        if progress <= walked {
            Some(Position::Track {
                index: (p.start + progress) % self.total_track_squares(),
            })
        } else if progress <= walked + self.steps_to_goal {
            Some(Position::Hallway {
                owner: player,
                step: progress - walked,
            })
        } else {
            None
        }
    }

    /// Every square of a player's trip, start first and goal last.
    pub fn path(&self, player: usize) -> Vec<Position> {
        (0..=self.trip_length())
            .map_while(|k| self.position_at(player, k))
            .collect()
    }

    /// Steps from `position` to the player's goal: ((entry − h) mod T) + G on
    /// the track, G − step in their own hallway, `None` in someone else's.
    /// On the track this counts to the next arrival at the entry; for a piece
    /// still on its start square, use [`Board::trip_length`] instead.
    pub fn distance_to_goal(&self, player: usize, position: Position) -> Option<usize> {
        let p = self.players.get(player)?;
        match position {
            Position::Track { index } if index < self.total_track_squares() => {
                let t = self.total_track_squares();
                Some((p.entry + t - index) % t + self.steps_to_goal)
            }
            Position::Hallway { owner, step } if owner == player && step <= self.steps_to_goal => {
                Some(self.steps_to_goal - step)
            }
            _ => None,
        }
    }

    /// (row, column) of a position in the board grid.
    pub fn grid_cell(&self, position: Position) -> (usize, usize) {
        match position {
            Position::Track { index } => (index / self.track_length, index % self.track_length),
            Position::Hallway { owner, step } => (owner, self.track_length + step - 1),
        }
    }
}
