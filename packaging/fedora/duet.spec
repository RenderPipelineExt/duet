%global debug_package %{nil}

Name:           duet
Version:        0.2.1
Release:        1%{?dist}
Summary:        Manage Sony DualSense and 8BitDo controllers on Linux
License:        GPL-3.0-or-later
Source0:        %{name}-%{version}.tar.gz
Source1:        %{name}-%{version}-vendor.tar.gz
ExclusiveArch:  x86_64 aarch64

BuildRequires:  cargo
BuildRequires:  rust
BuildRequires:  gcc
BuildRequires:  systemd-rpm-macros
BuildRequires:  desktop-file-utils

Requires:       hicolor-icon-theme
Requires:       fontconfig
Requires:       libxkbcommon.so.0()(64bit)
Requires:       libwayland-client.so.0()(64bit)
Requires:       libvulkan.so.1()(64bit)
Recommends:     bluez
Recommends:     rsms-inter-fonts

%description
duet shows everything a DualSense or DualSense Edge reports over USB or
Bluetooth: buttons, sticks, triggers, motion, touchpad and battery. It sets
the light bar, player LEDs, adaptive trigger effects, rumble, audio and mic
LED, and keeps a tray icon with the battery level. 8BitDo controllers work
too, with live input, rumble and battery where the driver reports it.
Includes a command line tool and a desktop app.

%prep
%autosetup -n %{name}-%{version}
tar -xzf %{SOURCE1}
mkdir -p .cargo
cat > .cargo/config.toml <<'CONFIG'
[source.crates-io]
replace-with = "vendored-sources"

[source.vendored-sources]
directory = "vendor"
CONFIG

%build
cargo build --offline --locked --release --workspace
for shell in bash zsh fish; do
    target/release/duet completions "$shell" > "duet.$shell"
done

%install
install -Dpm 0755 target/release/duet %{buildroot}%{_bindir}/duet
install -Dpm 0755 target/release/duet-gui %{buildroot}%{_bindir}/duet-gui

install -Dpm 0644 assets/duet.desktop %{buildroot}%{_datadir}/applications/duet.desktop
install -Dpm 0644 assets/duet-tray.desktop %{buildroot}%{_sysconfdir}/xdg/autostart/duet-tray.desktop
install -Dpm 0644 assets/icons/duet.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/duet.svg
install -Dpm 0644 assets/icons/duet-256.png %{buildroot}%{_datadir}/icons/hicolor/256x256/apps/duet.png
install -Dpm 0644 assets/70-duet.rules %{buildroot}%{_udevrulesdir}/70-duet.rules

install -Dpm 0644 duet.bash %{buildroot}%{_datadir}/bash-completion/completions/duet
install -Dpm 0644 duet.zsh %{buildroot}%{_datadir}/zsh/site-functions/_duet
install -Dpm 0644 duet.fish %{buildroot}%{_datadir}/fish/vendor_completions.d/duet.fish

%check
desktop-file-validate %{buildroot}%{_datadir}/applications/duet.desktop
desktop-file-validate %{buildroot}%{_sysconfdir}/xdg/autostart/duet-tray.desktop
cargo test --offline --locked --release --workspace

%files
%license LICENSE
%doc README.md
%{_bindir}/duet
%{_bindir}/duet-gui
%{_datadir}/applications/duet.desktop
%config(noreplace) %{_sysconfdir}/xdg/autostart/duet-tray.desktop
%{_datadir}/icons/hicolor/scalable/apps/duet.svg
%{_datadir}/icons/hicolor/256x256/apps/duet.png
%{_udevrulesdir}/70-duet.rules
%{_datadir}/bash-completion/completions/duet
%{_datadir}/zsh/site-functions/_duet
%{_datadir}/fish/vendor_completions.d/duet.fish

%changelog
* Sat Dec 05 2026 duet contributors - 0.2.1-1
- Give the logged-in user access to 8BitDo and Switch Pro input devices

* Sat Dec 05 2026 duet contributors - 0.2.0-1
- Support 8BitDo controllers in X, D and Switch modes

* Thu Dec 03 2026 duet contributors - 0.1.0-1
- Initial package
