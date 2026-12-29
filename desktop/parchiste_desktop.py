#!/usr/bin/env python3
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
The rules, and the texts of the buttons, come from the library. Scroll to zoom, drag to move, double-click to zoom
in on a spot or back out to the whole board, Escape or Back to return to the
start screen. A config the library rejects is shown as a list of reasons, not a
crash.

The library is reached through its UniFFI Python bindings, `parchiste.py`,
which load `libparchiste.so` from the folder they are in.
"""

import math
import random
import threading

import cairo
import gi

gi.require_version("Gtk", "3.0")
gi.require_version("Gdk", "3.0")
gi.require_version("Rsvg", "2.0")
from gi.repository import Gdk, GLib, Gtk, Rsvg  # noqa: E402

from parchiste import (  # noqa: E402
    Game,
    TagFilter,
    TagMatch,
    all_tags,
    default_board_config,
    default_dice_sides,
    player_colors,
    render_board_svg,
    search_abilities,
)

# How large one square can get when zoomed all the way in, in pixels.
MAX_CELL_SIZE = 120.0
# Zoom factor of a double-click on a board shown whole.
DOUBLE_CLICK_ZOOM = 4.0
# Zoom factor of one scroll-wheel notch.
SCROLL_ZOOM = 1.2
# How the chosen tags of a group can be combined; the first is the default.
TAG_MATCHES = [("Any", TagMatch.ANY), ("All", TagMatch.ALL), ("None", TagMatch.NONE)]
# How far the pointer can move during a click before it is a drag, in pixels.
CLICK_SLOP = 6.0
# How far from its centre a pawn can be clicked, however small it is drawn.
MIN_PAWN_REACH = 16.0
# How much bigger a pawn looks in the middle of a hop.
HOP_GROWTH = 0.35


def _uint(text, fallback):
    try:
        value = int(text.strip())
    except ValueError:
        return fallback
    return value if value >= 0 else fallback


def config_from_form(defaults, fields, goal_is_cell):
    """Reads the form back into board parameters, as the Android app does: a
    field that is not a number keeps the default value; an empty start offset
    means "start at the entry"."""
    gaps = []
    for part in fields["safe_gap_pattern"].split(","):
        gap = _uint(part, None)
        if gap is not None:
            gaps.append(gap)
    start = fields["start_offset"].strip()
    defaults.player_count = _uint(fields["player_count"], defaults.player_count)
    defaults.pawn_count = _uint(fields["pawn_count"], defaults.pawn_count)
    defaults.track_length = _uint(fields["track_length"], defaults.track_length)
    defaults.hallway_length = _uint(fields["hallway_length"], defaults.hallway_length)
    defaults.goal_is_cell = goal_is_cell
    defaults.safe_gap_pattern = gaps or defaults.safe_gap_pattern
    defaults.start_offset = None if not start else _uint(start, defaults.start_offset)
    return defaults


def dice_sides_from_form(text):
    """The dice sides typed in the form, or the default if they are not a
    number from 1 to the largest the library takes."""
    sides = _uint(text, 0)
    return sides if 1 <= sides <= 0xFFFFFFFF else default_dice_sides()


def rgba(color):
    """A colour from the library, #rrggbb, for GTK."""
    result = Gdk.RGBA()
    result.parse(color)
    return result


def load_board(config, dice_sides, automatic):
    """Builds the board in Rust, parses its SVG and starts a game on it,
    where the automatic players, from 1, play by themselves. Slow for big boards:
    call it off the main thread. Returns (game, (handle, width,
    height, cell_size)) or an error message."""
    try:
        board = render_board_svg(config)
        handle = Rsvg.Handle.new_from_data(board.svg.encode("utf-8"))
        size = board.width, board.height, board.cell_size
        return Game.with_abilities(config, dice_sides, automatic), (handle, *size)
    except MemoryError:
        return "The board is too large for this computer's memory."
    except Exception as e:  # the library's ParchisteError, or a parse error
        return str(e)


def abilities_of(game):
    """Every ability, by its number, with what it costs in a game."""
    return {a.number: a for a in game.abilities()}


def ability_markup(ability):
    """What an ability is called and does, for a label."""
    escape = GLib.markup_escape_text
    text = f"<b>{escape(ability.name)}</b>\n{escape(ability.effect)}"
    if ability.nerf:
        text += f"\n<small><i>{escape(ability.nerf)}</i></small>"
    return text


def pawn_on_path(path, t):
    """Where a moving pawn is, at t from 0 to 1 of its move: (x, y, size), the
    size relative to a still pawn."""
    hops = len(path) - 1
    hop = min(int(t * hops), hops - 1)
    f = t * hops - hop
    a, b = path[hop], path[hop + 1]
    size = 1 + HOP_GROWTH * math.sin(math.pi * f)
    return a.x + (b.x - a.x) * f, a.y + (b.y - a.y) * f, size


def position_at(moves, elapsed):
    """Where a pawn with these moves is, that many milliseconds after the
    action: (x, y, size), as in pawn_on_path."""
    started = [m for m in moves if m.delay_ms <= elapsed]
    move = started[-1] if started else moves[0]
    t = (elapsed - move.delay_ms) / move.duration_ms
    return pawn_on_path(move.path, min(max(t, 0.0), 1.0))


class StartScreen(Gtk.Box):
    LEFT = [
        ("player_count", "Player count"),
        ("pawn_count", "Pawns per team"),
        ("track_length", "Track length"),
        ("hallway_length", "Hallway length"),
        ("dice_sides", "Dice sides"),
    ]
    RIGHT = [
        ("safe_gap_pattern", "Safe gap pattern (comma-separated)"),
        ("start_offset", "Start offset (optional)"),
    ]

    def __init__(self, on_submit):
        super().__init__(orientation=Gtk.Orientation.VERTICAL, spacing=16)
        self.set_border_width(16)
        self.on_submit = on_submit

        # The defaults live in Rust; the form only shows and edits them.
        d = default_board_config()
        initial = {
            "player_count": str(d.player_count),
            "pawn_count": str(d.pawn_count),
            "track_length": str(d.track_length),
            "hallway_length": str(d.hallway_length),
            "dice_sides": str(default_dice_sides()),
            "safe_gap_pattern": ",".join(str(g) for g in d.safe_gap_pattern),
            "start_offset": "" if d.start_offset is None else str(d.start_offset),
        }

        title = Gtk.Label(xalign=0)
        title.set_markup("<span size='xx-large' weight='bold'>Parchiste</span>")
        self.pack_start(title, False, False, 0)

        teams = Gtk.Label(label="Teams: click one to change who plays it", xalign=0)
        self.pack_start(teams, False, False, 0)
        self.automatic = set()
        self.teams = Gtk.FlowBox(
            selection_mode=Gtk.SelectionMode.NONE, max_children_per_line=5
        )
        self.pack_start(self.teams, False, False, 0)

        columns = Gtk.Box(spacing=24, homogeneous=True)
        self.pack_start(columns, False, False, 0)
        self.entries = {}

        def column(fields):
            box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8)
            for key, label in fields:
                box.pack_start(Gtk.Label(label=label, xalign=0), False, False, 0)
                entry = Gtk.Entry(text=initial[key], activates_default=True)
                box.pack_start(entry, False, False, 0)
                self.entries[key] = entry
            columns.pack_start(box, True, True, 0)
            return box

        left = column(self.LEFT)
        row = Gtk.Box(spacing=8)
        row.pack_start(Gtk.Label(label="Goal is cell", xalign=0), True, True, 0)
        self.goal_is_cell = Gtk.Switch(active=d.goal_is_cell)
        row.pack_start(self.goal_is_cell, False, False, 0)
        left.pack_start(row, False, False, 8)

        right = column(self.RIGHT)
        self.button = Gtk.Button(label="Build Board", can_default=True)
        self.button.get_style_context().add_class("suggested-action")
        self.button.connect("clicked", self._submit)
        right.pack_start(self.button, False, False, 8)

        self.entries["player_count"].connect("changed", lambda _e: self._show_teams())
        self._show_teams()

    def _players(self):
        """How many there are, as config_from_form reads it."""
        text = self.entries["player_count"].get_text()
        return _uint(text, default_board_config().player_count)

    def _show_teams(self):
        """A button for each team, to choose who plays it: a person or the game."""
        for child in self.teams.get_children():
            child.destroy()
        colors = player_colors(min(self._players(), 0xFFFFFFFF))
        for player, color in enumerate(colors, start=1):
            button = Gtk.ToggleButton(active=player in self.automatic)
            label = Gtk.Label()
            button.add(label)
            self._label_team(label, player, color)
            button.connect("toggled", self._toggle_team, label, player, color)
            self.teams.add(button)
        self.teams.show_all()

    def _label_team(self, label, player, color):
        who = "automatic" if player in self.automatic else "manual"
        label.set_markup(f"<span foreground='{color}'>⬤</span> Player {player}: {who}")

    def _toggle_team(self, button, label, player, color):
        if button.get_active():
            self.automatic.add(player)
        else:
            self.automatic.discard(player)
        self._label_team(label, player, color)

    def _submit(self, _button):
        fields = {key: entry.get_text() for key, entry in self.entries.items()}
        config = config_from_form(
            default_board_config(), fields, self.goal_is_cell.get_active()
        )
        automatic = sorted(p for p in self.automatic if p <= self._players())
        self.on_submit(config, dice_sides_from_form(fields["dice_sides"]), automatic)


class ZoomableBoard(Gtk.DrawingArea):
    """Shows the board's SVG filling the window, with the pawns on top.

    The board never changes, so its drawing is cached and only redone when the
    view moves or resizes, from the vectors so it stays sharp at any zoom. The
    pawns are never cached: they are drawn anew over it each frame."""

    def __init__(self, handle, width, height, cell_size, on_pawn, on_square):
        super().__init__(can_focus=True)
        self.on_pawn = on_pawn
        self.on_square = on_square
        self.pawns = []
        # The markers of the abilities, and the squares to choose from.
        self.tokens = []
        self.squares = []
        # The square where the selected pawn would land.
        self.target = None
        # The moves being shown, and the milliseconds since they started.
        self.moves = []
        self.elapsed = 0.0
        # The drawn board, and the view it was drawn for.
        self.cache = None
        self.cache_key = None
        self.handle = handle
        self.board_w = width
        self.board_h = height
        self.cell_size = cell_size
        # Screen position = offset + board position × scale. 0 = not fitted yet.
        self.scale = 0.0
        self.ox = self.oy = 0.0
        self.drag = None
        # Where the button went down, until the pointer moves too far to click.
        self.click = None
        self.click_on_pawn = False
        self.pinch_start = None

        self.add_events(
            Gdk.EventMask.BUTTON_PRESS_MASK
            | Gdk.EventMask.BUTTON_RELEASE_MASK
            | Gdk.EventMask.POINTER_MOTION_MASK
            | Gdk.EventMask.SCROLL_MASK
            | Gdk.EventMask.SMOOTH_SCROLL_MASK
            | Gdk.EventMask.TOUCH_MASK
        )
        self.connect("draw", self._draw)
        self.connect("size-allocate", self._resized)
        self.connect("button-press-event", self._press)
        self.connect("button-release-event", self._release)
        self.connect("motion-notify-event", self._motion)
        self.connect("scroll-event", self._scroll)

        # Pinch on a touchscreen or touchpad.
        self.pinch = Gtk.GestureZoom.new(self)
        self.pinch.connect("begin", self._pinch_begin)
        self.pinch.connect("scale-changed", self._pinch_changed)

    def _view(self):
        a = self.get_allocation()
        return a.width, a.height

    def _fit_scale(self):
        w, h = self._view()
        return min(w / self.board_w, h / self.board_h)

    def _max_scale(self):
        return max(self._fit_scale() * DOUBLE_CLICK_ZOOM, MAX_CELL_SIZE / self.cell_size)

    def _clamp(self, ox, oy, s):
        """Keeps the board on screen: centred along a side it fits, else edge
        to edge."""
        w, h = self._view()

        def axis(value, view, content):
            size = content * s
            if size <= view:
                return (view - size) / 2
            return min(max(value, view - size), 0.0)

        return axis(ox, w, self.board_w), axis(oy, h, self.board_h)

    def zoom_to(self, new_scale, fx, fy, pan_x=0.0, pan_y=0.0):
        """Sets the scale, keeping the board point under (fx, fy) where it is."""
        s = min(max(new_scale, self._fit_scale()), self._max_scale())
        ox = fx - (fx - self.ox) * (s / self.scale) + pan_x
        oy = fy - (fy - self.oy) * (s / self.scale) + pan_y
        self.ox, self.oy = self._clamp(ox, oy, s)
        self.scale = s
        self.queue_draw()

    def fit(self):
        self.scale = self._fit_scale()
        self.ox, self.oy = self._clamp(0.0, 0.0, self.scale)
        self.queue_draw()

    def _resized(self, _widget, alloc):
        if alloc.width <= 0 or alloc.height <= 0:
            return
        if self.scale == 0.0:
            self.fit()
        else:
            self.zoom_to(self.scale, 0.0, 0.0)

    def _draw(self, _widget, cr):
        if self.scale <= 0.0:
            return
        cr.set_source_surface(self._board_surface(), 0, 0)
        cr.paint()
        cr.translate(self.ox, self.oy)
        cr.scale(self.scale, self.scale)
        for token in self.tokens:
            self._draw_token(cr, token)
        # What can be chosen waits for the pawns on their way.
        for square in [] if self.moves else self.squares:
            self._draw_square(cr, square)
        if self.target is not None and not self.moves:
            self._draw_target(cr, self.target)
        moving = []
        for pawn in self.pawns:
            moves = [m for m in self.moves if m.id == pawn.id]
            if moves:
                moving.append((pawn, moves))
            else:
                self._draw_pawn(cr, pawn, pawn.x, pawn.y, pawn.radius)
        # Last, so they pass over the others.
        for pawn, moves in moving:
            x, y, size = position_at(moves, self.elapsed)
            self._draw_pawn(cr, pawn, x, y, pawn.radius * size)

    def _board_surface(self):
        """The board as seen now: the cached drawing if the view is the same."""
        w, h = self._view()
        key = (w, h, self.get_scale_factor(), self.scale, self.ox, self.oy)
        if key != self.cache_key:
            # Made by the window, so it has the screen's pixel density.
            surface = self.get_window().create_similar_surface(
                cairo.CONTENT_COLOR_ALPHA, w, h
            )
            cr = cairo.Context(surface)
            cr.translate(self.ox, self.oy)
            cr.scale(self.scale, self.scale)
            rect = Rsvg.Rectangle()
            rect.x, rect.y, rect.width, rect.height = 0, 0, self.board_w, self.board_h
            self.handle.render_document(cr, rect)
            self.cache, self.cache_key = surface, key
        return self.cache

    def _draw_target(self, cr, target):
        color = rgba(target.color)
        line = target.size * 0.12
        side = target.size - line
        cr.rectangle(target.x + line / 2, target.y + line / 2, side, side)
        cr.set_source_rgba(color.red, color.green, color.blue, 0.45)
        cr.fill_preserve()
        cr.set_source_rgb(0.13, 0.13, 0.13)
        cr.set_line_width(line)
        cr.stroke()

    def _draw_token(self, cr, token):
        """A marker: a tile of its team's colour with the first letter of its
        ability."""
        side = token.size * 0.7
        x, y = token.x - side / 2, token.y - side / 2
        cr.rectangle(x, y, side, side)
        Gdk.cairo_set_source_rgba(cr, rgba(token.color))
        cr.fill_preserve()
        cr.set_source_rgb(0.13, 0.13, 0.13)
        cr.set_line_width(token.size * 0.06)
        cr.stroke()
        cr.rectangle(x + side * 0.15, y + side * 0.15, side * 0.7, side * 0.7)
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.8)
        cr.fill()
        dark = Gdk.RGBA(0.13, 0.13, 0.13, 1.0)
        self._draw_text(cr, token.label[0], token.x, token.y, side * 0.6, dark)

    def _draw_square(self, cr, square):
        """A square that can be chosen."""
        line = square.size * 0.1
        side = square.size - line
        cr.rectangle(square.x + line / 2, square.y + line / 2, side, side)
        cr.set_source_rgba(1.0, 0.76, 0.03, 0.4)
        cr.fill_preserve()
        cr.set_source_rgb(1.0, 0.76, 0.03)
        cr.set_line_width(line)
        cr.stroke()

    def _draw_pawn(self, cr, pawn, x, y, radius):
        if pawn.selected:
            cr.arc(x, y, radius * 1.6, 0, 2 * math.pi)
            cr.set_source_rgb(0.13, 0.13, 0.13)
            cr.fill()
        if pawn.movable or pawn.selected:
            cr.arc(x, y, radius * 1.35, 0, 2 * math.pi)
            cr.set_source_rgb(1.0, 0.76, 0.03)
            cr.fill()
        cr.new_path()
        cr.arc(x, y, radius, 0, 2 * math.pi)
        Gdk.cairo_set_source_rgba(cr, rgba(pawn.color))
        cr.fill_preserve()
        cr.set_source_rgb(0.13, 0.13, 0.13)
        cr.set_line_width(radius * 0.2)
        cr.stroke()

        text = str(pawn.number)
        size = radius * (1.3 if len(text) == 1 else 1.0)
        self._draw_text(cr, text, x, y, size, rgba(pawn.number_color))
        if pawn.has_key or pawn.points > 0:
            self._draw_badge(cr, pawn, x + radius * 0.75, y - radius * 0.75, radius * 0.6)

    def _draw_badge(self, cr, pawn, x, y, radius):
        """What a pawn holds: a key on gold, or its points on white."""
        dark = Gdk.RGBA(0.13, 0.13, 0.13, 1.0)
        cr.new_path()
        cr.arc(x, y, radius, 0, 2 * math.pi)
        if pawn.has_key:
            cr.set_source_rgb(1.0, 0.84, 0.0)
        else:
            cr.set_source_rgb(1.0, 1.0, 1.0)
        cr.fill_preserve()
        Gdk.cairo_set_source_rgba(cr, dark)
        cr.set_line_width(radius * 0.15)
        cr.stroke()
        if not pawn.has_key:
            self._draw_text(cr, str(pawn.points), x, y, radius * 1.2, dark)
            return
        # The key: its ring, its shaft and two teeth.
        cr.set_line_width(radius * 0.2)
        cr.arc(x - radius * 0.35, y, radius * 0.25, 0, 2 * math.pi)
        cr.stroke()
        cr.move_to(x - radius * 0.1, y)
        cr.line_to(x + radius * 0.65, y)
        for tooth in (0.3, 0.55):
            cr.move_to(x + radius * tooth, y)
            cr.line_to(x + radius * tooth, y + radius * 0.3)
        cr.stroke()

    def _draw_text(self, cr, text, x, y, size, color):
        """Writes a text centred on a point."""
        cr.select_font_face("sans-serif", cairo.FONT_SLANT_NORMAL, cairo.FONT_WEIGHT_BOLD)
        cr.set_font_size(size)
        options = cairo.FontOptions()
        # Not rounded to whole pixels, so it does not shake while moving.
        options.set_hint_metrics(cairo.HINT_METRICS_OFF)
        options.set_hint_style(cairo.HINT_STYLE_NONE)
        cr.set_font_options(options)
        left, top, width, height = cr.text_extents(text)[:4]
        cr.move_to(x - left - width / 2, y - top - height / 2)
        Gdk.cairo_set_source_rgba(cr, color)
        cr.show_text(text)

    def show_view(self, view, on_done=None):
        """Shows the pawns, the markers and what can be chosen. If pawns move,
        they hop along their paths first, and on_done is called when the last
        one arrives."""
        moves = view.moves
        self.pawns = view.pawns
        self.tokens = view.tokens
        self.target = view.target
        self.squares = view.squares
        self.queue_draw()
        if not moves:
            return
        if not self.get_settings().get_property("gtk-enable-animations"):
            on_done()
            return
        self.moves, self.elapsed = moves, 0.0
        end = max(m.delay_ms + m.duration_ms for m in moves)
        start = None

        def tick(_widget, clock):
            nonlocal start
            now = clock.get_frame_time()  # microseconds
            if start is None:
                start = now
            self.elapsed = (now - start) / 1000
            self.queue_draw()
            if self.elapsed < end:
                return GLib.SOURCE_CONTINUE
            self.moves = []
            on_done()
            return GLib.SOURCE_REMOVE

        self.add_tick_callback(tick)

    def _pawn_at(self, x, y):
        """The selectable pawn nearest to a point of the window, if any is close."""
        best, best_distance = None, math.inf
        for pawn in self.pawns:
            if not pawn.selectable:
                continue
            distance = math.hypot(
                self.ox + pawn.x * self.scale - x,
                self.oy + pawn.y * self.scale - y,
            )
            reach = max(pawn.radius * 1.35 * self.scale, MIN_PAWN_REACH)
            if distance <= reach and distance < best_distance:
                best, best_distance = pawn, distance
        return best

    def _square_at(self, x, y):
        """The square to choose at a point of the window, if any."""
        bx, by = (x - self.ox) / self.scale, (y - self.oy) / self.scale
        for square in self.squares:
            if 0 <= bx - square.x < square.size and 0 <= by - square.y < square.size:
                return square
        return None

    def _press(self, _widget, event):
        self.grab_focus()
        if event.button != 1 or self.scale <= 0.0:
            return False
        if event.type == Gdk.EventType._2BUTTON_PRESS:
            if self.click_on_pawn:
                return True  # two clicks for the pawn, not to zoom
            self.click = None
            if self.scale > self._fit_scale() * 1.01:
                self.fit()
            else:
                self.zoom_to(self.scale * DOUBLE_CLICK_ZOOM, event.x, event.y)
            return True
        if event.type != Gdk.EventType.BUTTON_PRESS:
            return True
        self.drag = self.click = (event.x, event.y)
        return True

    def _release(self, _widget, event):
        if event.button == 1:
            self.drag = None
            if self.click is not None:
                self.click = None
                square = self._square_at(event.x, event.y)
                pawn = self._pawn_at(event.x, event.y)
                self.click_on_pawn = pawn is not None or square is not None
                if square is not None:
                    self.on_square(square.id)
                elif pawn is not None:
                    self.on_pawn(pawn.id)
        return False

    def _motion(self, _widget, event):
        if self.drag is None or self.scale <= 0.0:
            return False
        if self.click is not None:
            if math.dist(self.click, (event.x, event.y)) <= CLICK_SLOP:
                return True
            self.click = None
        dx, dy = event.x - self.drag[0], event.y - self.drag[1]
        self.drag = (event.x, event.y)
        self.ox, self.oy = self._clamp(self.ox + dx, self.oy + dy, self.scale)
        self.queue_draw()
        return True

    def _scroll(self, _widget, event):
        if self.scale <= 0.0:
            return False
        if event.direction == Gdk.ScrollDirection.UP:
            dy = -1.0
        elif event.direction == Gdk.ScrollDirection.DOWN:
            dy = 1.0
        elif event.direction == Gdk.ScrollDirection.SMOOTH:
            dy = event.get_scroll_deltas()[2]
        else:
            return False
        self.zoom_to(self.scale * SCROLL_ZOOM ** -dy, event.x, event.y)
        return True

    def _pinch_begin(self, gesture, _sequence):
        self.pinch_start = self.scale
        self.click = None

    def _pinch_changed(self, gesture, factor):
        if self.pinch_start and self.scale > 0.0:
            ok, fx, fy = gesture.get_bounding_box_center()
            if ok:
                self.zoom_to(self.pinch_start * factor, fx, fy)


class DiceBar(Gtk.Box):
    """Whose turn it is, the last roll, what to do next and the buttons to do
    it."""

    def __init__(self, abilities, on_action):
        super().__init__(orientation=Gtk.Orientation.VERTICAL, spacing=8)
        self.set_border_width(8)
        self.abilities = abilities
        self.on_action = on_action
        status = Gtk.Box(spacing=16, halign=Gtk.Align.CENTER)
        self.pack_start(status, False, False, 0)
        self.turn_color = Gdk.RGBA()
        self.turn = Gtk.DrawingArea(valign=Gtk.Align.CENTER)
        self.turn.set_size_request(24, 24)
        self.turn.connect("draw", self._draw_turn)
        status.pack_start(self.turn, False, False, 0)
        self.result = Gtk.Label(label="–")
        status.pack_start(self.result, False, False, 0)
        self.message = Gtk.Label(wrap=True, xalign=0)
        status.pack_start(self.message, False, False, 0)
        self.pawns = []
        info = Gtk.Button(label="Pawn abilities", valign=Gtk.Align.CENTER)
        info.connect("clicked", lambda _b: self._show_abilities())
        status.pack_start(info, False, False, 0)
        # As tall as a button even when empty, so the board keeps its size.
        self.actions = Gtk.FlowBox(
            selection_mode=Gtk.SelectionMode.NONE,
            max_children_per_line=12,
            halign=Gtk.Align.CENTER,
        )
        self.actions.set_size_request(-1, 40)
        self.pack_start(self.actions, False, False, 0)

    def _draw_turn(self, _widget, cr):
        cr.arc(12, 12, 11, 0, 2 * math.pi)
        Gdk.cairo_set_source_rgba(cr, self.turn_color)
        cr.fill()

    def show_view(self, view):
        self.pawns = view.pawns
        self.turn_color = rgba(view.turn_color)
        self.turn.queue_draw()
        self._show_roll(view.roll)
        self.message.set_text(view.message)
        self._show_actions(view.actions)

    def show_moving(self, view):
        """While a pawn moves: who moved it, with their roll, and nothing to
        press."""
        self.turn_color = rgba(view.moving_color)
        self.turn.queue_draw()
        self._show_roll(view.moving_roll)
        self._show_actions([])

    def _show_abilities(self):
        """What every pawn's abilities do."""
        dialog = Gtk.Dialog(
            title="Pawn abilities", transient_for=self.get_toplevel(), modal=True
        )
        dialog.add_button("Close", Gtk.ResponseType.CLOSE)
        dialog.set_default_size(560, 480)
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=12)
        box.set_border_width(12)
        for pawn in self.pawns:
            texts = [ability_markup(self.abilities[n]) for n in pawn.abilities]
            label = Gtk.Label(xalign=0, wrap=True)
            label.set_markup(
                f"<span background='{pawn.color}' foreground='{pawn.number_color}'>"
                f"<b> {pawn.number} </b></span>  "
                + ("\n".join(texts) or "None, or a secret")
            )
            box.pack_start(label, False, False, 0)
        scroller = Gtk.ScrolledWindow(hscrollbar_policy=Gtk.PolicyType.NEVER)
        scroller.add(box)
        dialog.get_content_area().pack_start(scroller, True, True, 0)
        dialog.connect("response", lambda d, _response: d.destroy())
        dialog.show_all()

    def _show_actions(self, actions):
        for child in self.actions.get_children():
            child.destroy()
        # Side by side; past four they wrap if the window is narrow.
        self.actions.set_min_children_per_line(min(len(actions), 4))
        for action in actions:
            button = Gtk.Button(label=action.label)
            button.connect("clicked", lambda _b, id=action.id: self.on_action(id))
            self.actions.add(button)
        self.actions.show_all()

    def _show_roll(self, roll):
        text = "–" if roll is None else roll
        self.result.set_markup(f"<span size='xx-large' weight='bold'>{text}</span>")


class AbilityScreen(Gtk.Box):
    """The team that picks, its pawns, and the abilities that nobody has: pick a
    pawn, an ability from the list, and confirm. Then it is the next team's turn."""

    def __init__(self, game, abilities, on_view):
        super().__init__(spacing=16)
        self.set_border_width(16)
        self.game = game
        self.abilities = abilities
        # Called with the game after each pick.
        self.on_view = on_view
        self.draft = None
        self.pawn = 0
        # The numbers of the abilities that the search finds.
        self.found = set()
        # For each group of tags to search by, the buttons of its tags and the
        # ones that say how to combine them, in the order of TAG_MATCHES.
        self.tag_groups = []

        side = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8)
        side.set_size_request(280, -1)
        self.pack_start(side, False, False, 0)
        self.title = Gtk.Label(xalign=0, wrap=True, max_width_chars=28)
        side.pack_start(self.title, False, False, 0)
        self.slots = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8)
        side.pack_start(self.slots, False, False, 0)
        self.pick = Gtk.Button(label="Pick an ability")
        self.pick.get_child().set_line_wrap(True)
        self.pick.get_style_context().add_class("suggested-action")
        self.pick.connect("clicked", lambda _b: self._pick(self._chosen()))
        side.pack_start(self.pick, False, False, 0)
        lucky = Gtk.Button(label="Random")
        lucky.connect("clicked", lambda _b: self._pick_random())
        side.pack_start(lucky, False, False, 0)
        self.keep = Gtk.Button(label="Keep these", no_show_all=True)
        self.keep.connect("clicked", lambda _b: self.on_view(self.game.skip_pick()))
        side.pack_start(self.keep, False, False, 0)

        right = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8)
        self.pack_start(right, True, True, 0)
        self.search = Gtk.SearchEntry()
        self.search.connect("search-changed", lambda _e: self._filter())
        bar = Gtk.Box(spacing=8)
        bar.pack_start(self.search, True, True, 0)
        self.tag_button = Gtk.MenuButton(label="Tags", popover=self._tag_popover())
        bar.pack_start(self.tag_button, False, False, 0)
        self.clear = Gtk.Button(label="Clear tags", sensitive=False)
        self.clear.connect("clicked", lambda _b: self._clear_tags())
        bar.pack_start(self.clear, False, False, 0)
        right.pack_start(bar, False, False, 0)
        self.list = Gtk.ListBox()
        self.list.set_filter_func(lambda row: self._is_shown(row.ability))
        self.list.connect("row-selected", lambda _l, _row: self._show_chosen())
        self.list.connect("row-activated", lambda _l, _row: self._show_chosen())
        for ability in self.abilities.values():
            row = Gtk.ListBoxRow()
            row.ability = ability
            label = Gtk.Label(xalign=0, wrap=True, margin=8)
            label.set_markup(ability_markup(ability))
            row.set_tooltip_text(" · ".join(ability.tags))
            row.add(label)
            self.list.add(row)
        self.scroller = Gtk.ScrolledWindow(hscrollbar_policy=Gtk.PolicyType.NEVER)
        self.scroller.add(self.list)
        right.pack_start(self.scroller, True, True, 0)
        self.show_all()

    def _tag_popover(self):
        """Every tag, by group, and how the chosen ones of each are combined."""
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6, margin=12)
        for group in all_tags():
            header = Gtk.Box(spacing=8)
            header.pack_start(Gtk.Label(label=group.name, xalign=0), True, True, 0)
            matches = []
            for name, _match in TAG_MATCHES:
                first = matches[0] if matches else None
                radio = Gtk.RadioButton.new_with_label_from_widget(first, name)
                radio.connect("toggled", lambda b: b.get_active() and self._filter())
                matches.append(radio)
                header.pack_start(radio, False, False, 0)
            box.add(header)
            flow = Gtk.FlowBox(
                selection_mode=Gtk.SelectionMode.NONE, max_children_per_line=6, homogeneous=False
            )
            tags = []
            for tag in group.tags:
                button = Gtk.ToggleButton(label=tag)
                button.connect("toggled", lambda _b: self._filter())
                tags.append(button)
                flow.add(button)
            self.tag_groups.append((tags, matches))
            box.add(flow)
        scroller = Gtk.ScrolledWindow(hscrollbar_policy=Gtk.PolicyType.NEVER)
        scroller.set_size_request(640, 420)
        scroller.add(box)
        scroller.show_all()
        popover = Gtk.Popover()
        popover.add(scroller)
        return popover

    def _clear_tags(self):
        for tags, matches in self.tag_groups:
            for button in tags:
                button.set_active(False)
            matches[0].set_active(True)

    def show_draft(self, draft):
        """Starts a new pick, with nothing chosen."""
        self.draft = draft
        self.taken = set(draft.taken)
        text = GLib.markup_escape_text(draft.text)
        self.title.set_markup(f"<big><span foreground='{draft.color}'>⬤</span> <b>{text}</b></big>")
        empty = [p.index for p in draft.pawns if p.ability is None]
        self.pawn = empty[0] if empty else 0
        for child in self.slots.get_children():
            child.destroy()
        group = None
        for pawn in draft.pawns:
            name = "no ability yet" if pawn.ability is None else self.abilities[pawn.ability].name
            slot = Gtk.RadioButton.new_with_label_from_widget(group, f"Pawn {pawn.number}: {name}")
            group = group or slot
            slot.set_active(pawn.index == self.pawn)
            slot.set_sensitive(pawn.ability is None or draft.can_skip)
            slot.connect("toggled", self._choose_pawn, pawn.index)
            self.slots.pack_start(slot, False, False, 0)
        self.slots.show_all()
        self.keep.set_visible(draft.can_skip)
        self.search.set_text("")
        self._clear_tags()
        left = len(self.abilities) - len(self.taken)
        self.search.set_placeholder_text(f"Search {left} abilities")
        self.list.unselect_all()
        self._filter()
        self.scroller.get_vadjustment().set_value(0)
        self._show_chosen()

    def _choose_pawn(self, slot, index):
        if slot.get_active():
            self.pawn = index

    def _filter(self):
        filters = []
        for tags, matches in self.tag_groups:
            chosen = [b.get_label() for b in tags if b.get_active()]
            how = next(m for b, (_name, m) in zip(matches, TAG_MATCHES) if b.get_active())
            if chosen:
                filters.append(TagFilter(tags=chosen, matching=how))
        self.found = set(search_abilities(self.search.get_text(), filters))
        count = sum(len(f.tags) for f in filters)
        self.tag_button.set_label(f"Tags ({count})" if count else "Tags")
        self.clear.set_sensitive(count > 0)
        self.list.invalidate_filter()

    def _is_shown(self, ability):
        if self.draft is None or ability.number in self.taken:
            return False
        return ability.number in self.found

    def _chosen(self):
        row = self.list.get_selected_row()
        return row.ability if row and self._is_shown(row.ability) else None

    def _show_chosen(self):
        ability = self._chosen()
        self.pick.set_sensitive(ability is not None)
        self.pick.set_label(f"Pick {ability.name}" if ability else "Pick an ability")

    def _pick(self, ability):
        if ability is not None:
            self.on_view(self.game.pick_ability(self.pawn, ability.number))

    def _pick_random(self):
        shown = [a for a in self.abilities.values() if self._is_shown(a)]
        if shown:
            self._pick(random.choice(shown))


class BoardScreen(Gtk.Stack):
    """Spinner while the board is built, then the board and the dice, or the
    reasons the board could not be built."""

    def __init__(self, config, dice_sides, automatic, on_back):
        super().__init__()
        self.dice_sides = dice_sides
        self.automatic = automatic
        self.on_back = on_back
        spinner = Gtk.Spinner(active=True, halign=Gtk.Align.CENTER, valign=Gtk.Align.CENTER)
        spinner.set_size_request(48, 48)
        self.add_named(spinner, "loading")
        self.show_all()
        threading.Thread(target=self._load, args=(config,), daemon=True).start()

    def _load(self, config):
        result = load_board(config, self.dice_sides, self.automatic)
        GLib.idle_add(self._loaded, result)

    def _loaded(self, result):
        board = None
        if isinstance(result, str):
            box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=16)
            box.set_border_width(16)
            label = Gtk.Label(xalign=0, yalign=0, selectable=True, wrap=True)
            label.set_markup(
                "<span foreground='#b3261e'>%s</span>" % GLib.markup_escape_text(result)
            )
            box.pack_start(label, False, False, 0)
            back = Gtk.Button(label="Back", halign=Gtk.Align.START)
            back.connect("clicked", lambda _b: self.on_back())
            box.pack_start(back, False, False, 0)
            scroller = Gtk.ScrolledWindow()
            scroller.add(box)
            child = scroller
        else:
            game, drawing = result
            abilities = abilities_of(game)
            board = ZoomableBoard(
                *drawing,
                on_pawn=lambda pawn: click(pawn),
                on_square=lambda square: act(square),
            )
            dice = DiceBar(abilities, on_action=lambda action: act(action))
            timer = None  # until the game goes on by itself, if it does

            def go_on():
                nonlocal timer
                timer = None
                show(game.go_on())
                return False

            def cancel(_widget):
                nonlocal timer
                if timer is not None:
                    GLib.source_remove(timer)
                    timer = None

            board.connect("destroy", cancel)

            def click(pawn):
                if not board.moves:  # wait for the pawns on their way
                    show(game.click_pawn(pawn))

            def act(action):
                if not board.moves:
                    show(game.act(action))

            def settled(view):
                nonlocal timer
                if view.draft is not None:
                    picker.show_draft(view.draft)
                    self.set_visible_child(picker)
                elif self.get_visible_child() is picker:
                    self.set_visible_child(child)
                dice.show_view(view)
                # A click before the roll gets here too: keep its time.
                if view.goes_on and timer is None:
                    timer = GLib.timeout_add(view.delay_ms, go_on)

            def show(view):
                if view.moves:
                    dice.show_moving(view)
                    self.set_visible_child(child)
                board.show_view(view, on_done=lambda: settled(view))
                if not view.moves:
                    settled(view)

            child = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
            child.pack_start(board, True, True, 0)
            child.pack_start(dice, False, False, 0)
            # Where abilities are picked, before the match and during it.
            picker = AbilityScreen(game, abilities, on_view=show)
            self.add_named(picker, "picker")
        self.add_named(child, "result")
        child.show_all()
        self.set_visible_child(child)
        if board is not None:
            show(game.view())
        if board is not None:
            board.grab_focus()
        return False


class ParchisteWindow(Gtk.ApplicationWindow):
    def __init__(self, app):
        super().__init__(application=app, title="Parchiste")
        self.set_default_size(1000, 640)

        header = Gtk.HeaderBar(title="Parchiste", show_close_button=True)
        self.back = Gtk.Button.new_from_icon_name("go-previous-symbolic", Gtk.IconSize.BUTTON)
        self.back.set_tooltip_text("Back")
        self.back.connect("clicked", lambda _b: self.show_start())
        header.pack_start(self.back)
        self.set_titlebar(header)

        self.stack = Gtk.Stack(transition_type=Gtk.StackTransitionType.CROSSFADE)
        self.start = StartScreen(on_submit=self.show_board)
        scroller = Gtk.ScrolledWindow(hscrollbar_policy=Gtk.PolicyType.NEVER)
        scroller.add(self.start)
        self.stack.add_named(scroller, "start")
        self.add(self.stack)
        self.board = None

        self.connect("key-press-event", self._key)
        self.show_all()
        self.back.hide()
        self.start.button.grab_default()

    def show_board(self, config, dice_sides, automatic):
        self.board = BoardScreen(config, dice_sides, automatic, on_back=self.show_start)
        self.stack.add_named(self.board, "board")
        self.board.show()
        self.stack.set_visible_child(self.board)
        self.back.show()

    def show_start(self):
        self.stack.set_visible_child_name("start")
        self.back.hide()
        if self.board is not None:
            board, self.board = self.board, None
            # Drop the old board once the crossfade is over.
            GLib.timeout_add(500, lambda: board.destroy() or False)
        self.start.button.grab_default()

    def _key(self, _widget, event):
        if event.keyval == Gdk.KEY_Escape and self.board is not None:
            self.show_start()
            return True
        return False


class ParchisteApp(Gtk.Application):
    def __init__(self):
        super().__init__(application_id="com.parchiste.desktop")

    def do_activate(self):
        window = self.get_active_window() or ParchisteWindow(self)
        window.present()


def main():
    import sys

    return ParchisteApp().run(sys.argv)


if __name__ == "__main__":
    raise SystemExit(main())
