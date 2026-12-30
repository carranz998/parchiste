"""The screen where the teams pick the abilities of their pawns."""

import random

from gi.repository import GLib, Gtk

from parchiste import TagFilter, TagMatch, all_tags, search_abilities

from .markup import ability_markup

# How the chosen tags of a group can be combined; the first is the default.
TAG_MATCHES = [("Any", TagMatch.ANY), ("All", TagMatch.ALL), ("None", TagMatch.NONE)]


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
