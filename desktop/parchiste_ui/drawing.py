"""What is drawn on the board, in its units: the pawns, still or on their way, the
markers and the squares."""

import math

import cairo
from gi.repository import Gdk

from .markup import rgba

# How much bigger a pawn looks in the middle of a hop.
HOP_GROWTH = 0.35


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


def draw_target(cr, target):
    color = rgba(target.color)
    line = target.size * 0.12
    side = target.size - line
    cr.rectangle(target.x + line / 2, target.y + line / 2, side, side)
    cr.set_source_rgba(color.red, color.green, color.blue, 0.45)
    cr.fill_preserve()
    cr.set_source_rgb(0.13, 0.13, 0.13)
    cr.set_line_width(line)
    cr.stroke()


def draw_token(cr, token):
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
    _draw_text(cr, token.label[0], token.x, token.y, side * 0.6, dark)


def draw_square(cr, square):
    """A square that can be chosen."""
    line = square.size * 0.1
    side = square.size - line
    cr.rectangle(square.x + line / 2, square.y + line / 2, side, side)
    cr.set_source_rgba(1.0, 0.76, 0.03, 0.4)
    cr.fill_preserve()
    cr.set_source_rgb(1.0, 0.76, 0.03)
    cr.set_line_width(line)
    cr.stroke()


def draw_pawn(cr, pawn, x, y, radius):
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
    _draw_text(cr, text, x, y, size, rgba(pawn.number_color))
    if pawn.has_key or pawn.points > 0:
        _draw_badge(cr, pawn, x + radius * 0.75, y - radius * 0.75, radius * 0.6)


def _draw_badge(cr, pawn, x, y, radius):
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
        _draw_text(cr, str(pawn.points), x, y, radius * 1.2, dark)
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


def _draw_text(cr, text, x, y, size, color):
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
