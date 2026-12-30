"""The screen of a match: it loads the board and plays the game on it."""

import threading

from gi.repository import GLib, Gtk, Rsvg

from parchiste import Game, render_board_svg

from .ability_screen import AbilityScreen
from .dice_bar import DiceBar
from .zoomable_board import ZoomableBoard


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
