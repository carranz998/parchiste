"""The window, which goes from the start screen to the board and back."""

import sys

from gi.repository import Gdk, GLib, Gtk

from .board_screen import BoardScreen
from .start_screen import StartScreen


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
    return ParchisteApp().run(sys.argv)
