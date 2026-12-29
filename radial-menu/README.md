# rusty-radial-menu

A ring of shortcuts (apps, system actions, commands) that opens around the cursor when right and middle
click are pressed together,
written in Rust with GTK4 and gtk4-layer-shell. Entries are added and removed from the menu itself.

The chord is detected by the `radial-menu` Hyprland plugin in
[hyprland-plugins](../../hyprland-plugins/radial-menu), which holds the first press back until it knows
whether the other button follows. This daemon only draws the menu, so the plugin stays small and a crash here never
takes Hyprland down.

## How it works

1. The daemon listens on `$XDG_RUNTIME_DIR/rusty-radial-menu.sock` for `open <monitor> <x> <y>`.
2. It shows a full-screen overlay surface on that monitor, dims it, and draws the ring around the point.
3. On start, and whenever the trigger settings change, it runs
   `hyprctl eval 'hl.plugin.radial_menu.set_trigger(<button_a>, <button_b>, <ms>[, <notif_a>, <notif_b>])'`. The plugin sends `hello` when it
   loads, and the daemon answers the same way.
4. With `notifications_chord` on, the chord the menu does not use sends `notifications`, and the daemon runs
   `rusty-de --toggle-notifications` without showing the menu.

## Using the menu

- **Entries**: click one (or anywhere on its ring in its direction) to run it, or drag it to move it.
  Hovering outside the menu highlights nothing, and a click there closes it. Up to `max_actions`
  entries (10 by default) are shown: the first 6 on an inner ring, the rest on an outer ring.
  When the entry starts an installed app, rusty-de shows its launch animation until a window opens.
- **Center button**: shows the time and, when rusty-de reports a battery, its charge as a ring and a
  percentage, in the color rusty-de's bar uses. Clicking it opens edit mode with a settings panel
  (trigger buttons, notifications chord, chord window, max entries).
  Click an entry to remove it, or drag it to move it. Click the center again when
  done.
- **+**: shown while there are fewer than `max_actions` entries. It offers:
  - App: a grid of installed apps from their .desktop files, with their icons. Type to filter, Enter
    adds the first match, the wheel scrolls.
  - System action: lock, suspend, log out, screenshot, color picker, mute, overview, toggle layout,
    restart, power off.
    Toggle layout switches the active workspace between scrolling and the default tiling layout until
    the Hyprland config is reloaded. Its icon shows the current layout.
    Only actions whose program is installed and that are not in the menu yet are offered.
  - Command: adds an empty entry and opens the config file in your editor on its `exec` line. The menu
    reloads the file the next time it opens.
  - Status icon: notifications, sound, microphone, brightness, bluetooth, network or battery, with the icon and
    color rusty-de's bar shows and a ring for the level (volume, brightness, Wi-Fi signal, charge). Sound and
    microphone toggle mute, notifications opens its panel, and the rest open the control center.
    The wheel over sound, microphone or brightness changes its level by 5%. Brightness stops at 5%.
    Read from rusty-de each time the menu opens. Without rusty-de, a plain icon is shown.
  - Launcher: adds universal search (`~/.local/bin/rusty-universal-search-wrapped`), the same
    launcher as the dock. Shown when it is installed and not in the menu yet.
- **Esc** steps back one level, then closes. Clicking outside, on any monitor, or pressing another button
  closes.

## Configuration

`~/.config/rusty/radial-menu.toml`. The menu rewrites it when it changes, so comments are not kept.

```toml
trigger_buttons = [273, 274]  # evdev codes: 272 left, 273 right, 274 middle
chord_ms = 80                 # longest gap between the two presses
notifications_chord = false   # true: the other of right + middle and left + middle opens notifications
max_actions = 10              # most entries in the menu, 1 to 18
accent = ""                   # empty: the GTK theme's selection color, as the bar uses; or "#RRGGBB"
font = "Ubuntu"
icon_theme = ""               # empty: the GTK setting
editor_command = "alacritty -e ${EDITOR:-vi} +{line} {file}"

[[actions]]
label = "Terminal"
icon = "Alacritty"            # icon theme name, absolute path, or a built-in icon
exec = "alacritty"            # run with sh -c

[[actions]]
label = "Sound"
icon = "audio-volume-high-symbolic"   # shown when rusty-de is not running
exec = "wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle"
status = "speaker"            # notifications, speaker, microphone, brightness, bluetooth, network or battery
```

Built-in icons: lock, suspend, logout, screenshot, pipette, mute, overview, close-window, restart, power, code, terminal, bell,
layout-tiling, layout-scrolling.

A file that does not parse is reported with `notify-send`, and the menu keeps the last good version.

## Hyprland setup

```lua
-- autostart
hl.exec_cmd(home .. "/.nix-profile/bin/rusty-radial-menu")
-- the menu animates itself
hl.layer_rule({ match = { namespace = "rusty-radial-menu" }, no_anim = true })
```

and load `radial-menu.so` from hyprland-plugins.

## Installation

```bash
./install.sh            # install or upgrade with Nix
./install.sh status
./install.sh uninstall
```

## Development

```bash
cargo test
cargo run --example preview -- /tmp/frames   # renders menu frames to PNG
./test.sh                                    # tests, fmt, clippy, release build
```
