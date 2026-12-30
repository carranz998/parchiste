"""The start screen: the board parameters, the dice and who plays each team."""

from gi.repository import Gtk

from parchiste import default_board_config, default_dice_sides, player_colors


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
