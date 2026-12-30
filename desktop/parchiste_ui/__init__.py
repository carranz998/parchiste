"""Parchiste for the Ubuntu desktop.

The same app as on Android: a start screen that edits the board parameters,
starting from the library's defaults, and a board screen that shows the board
the Rust library builds and draws as SVG, with the pawns on top. The players
take turns, and the dice rolls by itself: a 5 brings a pawn out, other rolls are
spent on one of your pawns: click it to see where it would go and what else it
can do, as buttons under the board, and again to move it there, square by
square. If there is only one thing to do, it is done by itself after the roll.
Before the match each team picks an ability for each of its pawns, in turn; one
that was picked is gone for everybody. The teams set to automatic on the start
screen do all of this by themselves.
The rules, and the texts of the buttons, come from the library. Scroll to zoom,
drag to move, double-click to zoom in on a spot or back out to the whole board,
Escape or Back to return to the start screen. A config the library rejects is
shown as a list of reasons, not a crash.

The library is reached through its UniFFI Python bindings, `parchiste.py`,
which load `libparchiste.so` from the folder they are in.

Each screen has a module: `start_screen`, `ability_screen` and `board_screen`,
which is made of a `zoomable_board` and a `dice_bar`. `app` is the window that
goes from one to another.
"""

import gi

# Before any module of the package imports them.
gi.require_version("Gtk", "3.0")
gi.require_version("Gdk", "3.0")
gi.require_version("Rsvg", "2.0")
