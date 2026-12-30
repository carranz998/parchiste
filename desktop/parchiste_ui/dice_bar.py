"""What is under the board: the turn, the roll and the buttons."""

import math

from gi.repository import Gdk, Gtk

from .markup import ability_markup, rgba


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
            texts = [ability_markup(self.abilities[name]) for name in pawn.abilities]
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
