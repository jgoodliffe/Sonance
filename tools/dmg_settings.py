# dmgbuild settings for the Sonance disk image (used by tools/make_dmg.sh).
# The icon positions match the layout in tools/make_dmg_background.swift.
import os.path

app = defines["app"]  # noqa: F821 (dmgbuild provides `defines`)
name = os.path.basename(app)

format = "UDZO"
filesystem = "HFS+"
files = [app]
symlinks = {"Applications": "/Applications"}
icon = defines.get("icon")  # noqa: F821
badge_icon = None

background = defines["background"]  # noqa: F821
window_rect = ((200, 160), (640, 460))
show_status_bar = False
show_tab_view = False
show_toolbar = False
show_pathbar = False
show_sidebar = False
default_view = "icon-view"
include_icon_view_settings = True

icon_size = 112
text_size = 13
arrange_by = None
icon_locations = {name: (160, 150), "Applications": (480, 150)}
hide_extensions = [name]
