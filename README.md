# duet

Manage Sony DualSense and DualSense Edge controllers on Linux, over USB or Bluetooth.

8BitDo controllers (such as the Ultimate 2C) also work in all three modes: X, D and Switch. They show up in `list`, `info`, `battery`, `watch`, `rumble` and the app. Lights, adaptive triggers, audio, motion and touch need a DualSense.

| Mode   | Linux driver   | Rumble | Battery                  |
|--------|----------------|--------|--------------------------|
| X      | `xpad`         | yes    | only if the driver reports it |
| D      | `hid-generic`  | no     | no                       |
| Switch | `hid-nintendo` | yes    | yes                      |

In Switch mode the controller presents itself as a Nintendo Switch Pro Controller, so duet lists it as one.

## Install on Arch

```sh
cd packaging/arch
makepkg -si
```

## Install on Fedora

Needs `rpm-build`, `cargo`, `rust`, `gcc`, `systemd-rpm-macros` and `desktop-file-utils`.

```sh
packaging/fedora/build.sh
sudo dnf install packaging/fedora/rpmbuild/RPMS/*/duet-*.rpm
```

Both packages install a udev rule that gives the logged-in user access to the controller. They also start the tray at login; turn that off under Settings in the app.

## Command line

```sh
duet list                         # connected controllers
duet info                         # MAC, firmware, battery, headset
duet battery --json
duet watch                        # live buttons, sticks, motion, touchpad
duet light ff0080 --save          # --save also stores it for next time
duet player-leds 2 --brightness low
duet trigger right weapon 2 6 8
duet trigger both feedback 3 6
duet rumble 200 120 --ms 800
duet intensity --rumble 6 --trigger 8
duet mic-led pulse
duet volume speaker 60
duet power-off                    # Bluetooth only
duet config show | set <key> <value> | path | reset
duet completions fish
```

Pick a controller with `--device /dev/hidraw7`, `--device hidraw7`, `--device event21` or `--device <mac>`.

Settings are stored in `~/.config/duet/config.toml`. The app and the command line share this file.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
