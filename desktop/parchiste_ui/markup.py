"""Colours and texts of the library, for GTK."""

from gi.repository import Gdk, GLib


def rgba(color):
    """A colour from the library, #rrggbb, for GTK."""
    result = Gdk.RGBA()
    result.parse(color)
    return result


def ability_markup(ability):
    """What an ability is called and does, for a label."""
    escape = GLib.markup_escape_text
    text = f"<b>{escape(ability.name)}</b>\n{escape(ability.effect)}"
    if ability.nerf:
        text += f"\n<small><i>{escape(ability.nerf)}</i></small>"
    return text
