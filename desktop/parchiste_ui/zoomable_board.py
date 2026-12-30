"""The board, to zoom, move around and click on."""

import math

import cairo
from gi.repository import Gdk, GLib, Gtk, Rsvg

from .drawing import draw_pawn, draw_square, draw_target, draw_token, position_at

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
            draw_token(cr, token)
        # What can be chosen waits for the pawns on their way.
        for square in [] if self.moves else self.squares:
            draw_square(cr, square)
        if self.target is not None and not self.moves:
            draw_target(cr, self.target)
        moving = []
        for pawn in self.pawns:
            moves = [m for m in self.moves if m.id == pawn.id]
            if moves:
                moving.append((pawn, moves))
            else:
                draw_pawn(cr, pawn, pawn.x, pawn.y, pawn.radius)
        # Last, so they pass over the others.
        for pawn, moves in moving:
            x, y, size = position_at(moves, self.elapsed)
            draw_pawn(cr, pawn, x, y, pawn.radius * size)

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
