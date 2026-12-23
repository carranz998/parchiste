#!/usr/bin/env python3
"""Parchiste for the Ubuntu desktop.

The same app as on Android: a start screen that edits the board parameters,
starting from the library's defaults, and a board screen that shows the board
the Rust library builds and draws as SVG, with the pawns on top. The players
take turns, and the dice rolls by itself: a 5 brings a pawn out, other rolls move one of your pawns: click it
to see where it would go, and again to move it there, square by square. If only
one can move, it moves by itself after the roll. Scroll to zoom, drag to move, double-click to zoom
in on a spot or back out to the whole board, Escape or Back to return to the
start screen. A config the library rejects is shown as a list of reasons, not a
crash.

The library is reached through its UniFFI Python bindings, `parchiste.py`,
which load `libparchiste.so` from the folder they are in.
"""

import math
import threading

import cairo
import gi

gi.require_version("Gtk", "3.0")
gi.require_version("Gdk", "3.0")
gi.require_version("Rsvg", "2.0")
from gi.repository import Gdk, GLib, Gtk, Rsvg  # noqa: E402

from parchiste import (  # noqa: E402
    Game,
    default_board_config,
    default_dice_sides,
    render_board_svg,
    roll_delay_ms,
)

# How large one square can get when zoomed all the way in, in pixels.
MAX_CELL_SIZE = 120.0
# Zoom factor of a double-click on a board shown whole.
DOUBLE_CLICK_ZOOM = 4.0
# Zoom factor of one scroll-wheel notch.
SCROLL_ZOOM = 1.2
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
    defaults.track_length = _uint(fields["track_length"], defaults.track_length)
    defaults.hallway_length = _uint(fields["hallway_length"], defaults.hallway_length)
    defaults.goal_is_cell = goal_is_cell
    defaults.safe_gap_pattern = gaps or defaults.safe_gap_pattern
    defaults.safe_anchor_distance = _uint(
        fields["safe_anchor_distance"], defaults.safe_anchor_distance
    )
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


def load_board(config, dice_sides):
    """Builds the board in Rust, parses its SVG and starts a game on it. Slow
    for big boards: call it off the main thread. Returns (game, (handle, width,
    height, cell_size)) or an error message."""
    try:
        board = render_board_svg(config)
        handle = Rsvg.Handle.new_from_data(board.svg.encode("utf-8"))
        size = board.width, board.height, board.cell_size
        return Game(config, dice_sides), (handle, *size)
    except MemoryError:
        return "The board is too large for this computer's memory."
    except Exception as e:  # the library's ParchisteError, or a parse error
        return str(e)


def pawn_on_path(path, t):
    """Where a moving pawn is, at t from 0 to 1 of its move: (x, y, size), the
    size relative to a still pawn."""
    hops = len(path) - 1
    hop = min(int(t * hops), hops - 1)
    f = t * hops - hop
    a, b = path[hop], path[hop + 1]
    size = 1 + HOP_GROWTH * math.sin(math.pi * f)
    return a.x + (b.x - a.x) * f, a.y + (b.y - a.y) * f, size


class StartScreen(Gtk.Box):
    LEFT = [
        ("player_count", "Player count"),
        ("track_length", "Track length"),
        ("hallway_length", "Hallway length"),
        ("dice_sides", "Dice sides"),
    ]
    RIGHT = [
        ("safe_gap_pattern", "Safe gap pattern (comma-separated)"),
        ("safe_anchor_distance", "Safe anchor distance"),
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
            "track_length": str(d.track_length),
            "hallway_length": str(d.hallway_length),
            "dice_sides": str(default_dice_sides()),
            "safe_gap_pattern": ",".join(str(g) for g in d.safe_gap_pattern),
            "safe_anchor_distance": str(d.safe_anchor_distance),
            "start_offset": "" if d.start_offset is None else str(d.start_offset),
        }

        title = Gtk.Label(xalign=0)
        title.set_markup("<span size='xx-large' weight='bold'>Parchiste</span>")
        self.pack_start(title, False, False, 0)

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

    def _submit(self, _button):
        fields = {key: entry.get_text() for key, entry in self.entries.items()}
        config = config_from_form(
            default_board_config(), fields, self.goal_is_cell.get_active()
        )
        self.on_submit(config, dice_sides_from_form(fields["dice_sides"]))


class ZoomableBoard(Gtk.DrawingArea):
    """Shows the board's SVG filling the window, with the pawns on top.

    The board never changes, so its drawing is cached and only redone when the
    view moves or resizes, from the vectors so it stays sharp at any zoom. The
    pawns are never cached: they are drawn anew over it each frame."""

    def __init__(self, handle, width, height, cell_size, on_pawn):
        super().__init__(can_focus=True)
        self.on_pawn = on_pawn
        self.pawns = []
        # The square where the selected pawn would land.
        self.target = None
        # The pawn on its way and how much of it is done, from 0 to 1.
        self.move = None
        self.move_t = 0.0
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
        if self.target is not None:
            self._draw_target(cr, self.target)
        moving = None
        for pawn in self.pawns:
            if self.move is not None and pawn.id == self.move.id:
                moving = pawn
            else:
                self._draw_pawn(cr, pawn, pawn.x, pawn.y, pawn.radius)
        # Last, so it passes over the others.
        if moving is not None:
            x, y, size = pawn_on_path(self.move.path, self.move_t)
            self._draw_pawn(cr, moving, x, y, moving.radius * size)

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

        # Its number, centred.
        text = str(pawn.number)
        cr.select_font_face("sans-serif", cairo.FONT_SLANT_NORMAL, cairo.FONT_WEIGHT_BOLD)
        cr.set_font_size(radius * (1.3 if len(text) == 1 else 1.0))
        options = cairo.FontOptions()
        # Not rounded to whole pixels, so it does not shake while moving.
        options.set_hint_metrics(cairo.HINT_METRICS_OFF)
        options.set_hint_style(cairo.HINT_STYLE_NONE)
        cr.set_font_options(options)
        left, top, width, height = cr.text_extents(text)[:4]
        cr.move_to(x - left - width / 2, y - top - height / 2)
        Gdk.cairo_set_source_rgba(cr, rgba(pawn.number_color))
        cr.show_text(text)

    def show_pawns(self, pawns, target=None, move=None, on_done=None):
        """Shows the pawns and the square the selected one would land on. With a move, its pawn hops along the path first, and
        on_done is called when it arrives."""
        self.pawns = pawns
        self.target = target
        self.queue_draw()
        if move is None:
            return
        if not self.get_settings().get_property("gtk-enable-animations"):
            on_done()
            return
        self.move, self.move_t = move, 0.0
        start = None

        def tick(_widget, clock):
            nonlocal start
            now = clock.get_frame_time()  # microseconds
            if start is None:
                start = now
            self.move_t = min((now - start) / (move.duration_ms * 1000), 1.0)
            self.queue_draw()
            if self.move_t < 1.0:
                return GLib.SOURCE_CONTINUE
            self.move = None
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
                pawn = self._pawn_at(event.x, event.y)
                self.click_on_pawn = pawn is not None
                if pawn is not None:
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
    """Whose turn it is, the last roll and what to do next."""

    def __init__(self):
        super().__init__(spacing=16, halign=Gtk.Align.CENTER)
        self.set_border_width(8)
        self.turn_color = Gdk.RGBA()
        self.turn = Gtk.DrawingArea(valign=Gtk.Align.CENTER)
        self.turn.set_size_request(24, 24)
        self.turn.connect("draw", self._draw_turn)
        self.pack_start(self.turn, False, False, 0)
        self.result = Gtk.Label(label="–")
        self.pack_start(self.result, False, False, 0)
        self.message = Gtk.Label()
        self.pack_start(self.message, False, False, 0)

    def _draw_turn(self, _widget, cr):
        cr.arc(12, 12, 11, 0, 2 * math.pi)
        Gdk.cairo_set_source_rgba(cr, self.turn_color)
        cr.fill()

    def show_view(self, view):
        self.turn_color = rgba(view.turn_color)
        self.turn.queue_draw()
        self._show_roll(view.roll)
        self.message.set_text(view.message)

    def show_moving(self, view):
        """While a pawn moves: the new roll, but still the player who rolled
        it."""
        self._show_roll(view.roll)

    def _show_roll(self, roll):
        text = "–" if roll is None else roll
        self.result.set_markup(f"<span size='xx-large' weight='bold'>{text}</span>")


class BoardScreen(Gtk.Stack):
    """Spinner while the board is built, then the board and the dice, or the
    reasons the board could not be built."""

    def __init__(self, config, dice_sides, on_back):
        super().__init__()
        self.dice_sides = dice_sides
        self.on_back = on_back
        spinner = Gtk.Spinner(active=True, halign=Gtk.Align.CENTER, valign=Gtk.Align.CENTER)
        spinner.set_size_request(48, 48)
        self.add_named(spinner, "loading")
        self.show_all()
        threading.Thread(target=self._load, args=(config,), daemon=True).start()

    def _load(self, config):
        result = load_board(config, self.dice_sides)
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
            board = ZoomableBoard(
                *drawing, on_pawn=lambda pawn: click(pawn)
            )
            dice = DiceBar()
            timer = None  # until the next roll, if one is due

            def roll():
                nonlocal timer
                timer = None
                show(game.roll())
                return False

            def cancel(_widget):
                nonlocal timer
                if timer is not None:
                    GLib.source_remove(timer)
                    timer = None

            board.connect("destroy", cancel)

            def click(pawn):
                if board.move is None:  # wait for the pawn on its way
                    show(game.click_pawn(pawn))

            def settled(view):
                nonlocal timer
                dice.show_view(view)
                # A click before the roll gets here too: keep its time.
                if view.can_roll and timer is None:
                    timer = GLib.timeout_add(roll_delay_ms(), roll)

            def show(view):
                if view.moved is None:
                    board.show_pawns(view.pawns, view.target)
                    settled(view)
                else:
                    dice.show_moving(view)
                    board.show_pawns(
                        view.pawns,
                        move=view.moved,
                        on_done=lambda: settled(view),
                    )

            show(game.view())
            child = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
            child.pack_start(board, True, True, 0)
            child.pack_start(dice, False, False, 0)
        self.add_named(child, "result")
        child.show_all()
        self.set_visible_child(child)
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

    def show_board(self, config, dice_sides):
        self.board = BoardScreen(config, dice_sides, on_back=self.show_start)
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
