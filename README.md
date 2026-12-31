# freebsd-rustdesk

FreeBSD port of RustDesk with the Flutter interface.

Each branch is named after the RustDesk version it packages.  This branch
packages `1.5.5`, which controls other computers and lets them control the
graphical session that is open on this one.

## Layout

| Path | Contents |
|---|---|
| `net/rustdesk` | The port |
| `net/rustdesk/Makefile.crates` | The Rust packages, from `Cargo.lock` |
| `net/rustdesk/files/linux-to-freebsd.sh` | Makes the conditions for Linux apply to FreeBSD too |
| `net/rustdesk/files/patch-*` | Changes to RustDesk, one patch for each file, on top of that |
| `net/rustdesk/files/crate-*.patch` | Changes to Rust packages |
| `net/rustdesk/files/pub-*.patch` | Changes to Dart packages |
| `tools` | Makes the file with the extra sources |

## Requirements

- FreeBSD on amd64.  Only 15.2 was tested.
- `devel/flutter` 3.50.4_2 or later, from
  [freebsd-flutter](https://github.com/rclenzi/freebsd-flutter).  With older
  revisions the window of the remote computer is empty on X11, or invisible on
  Wayland from the second connection on.

## Building

`devel/flutter` is not in the ports tree.  Use both repositories as overlays;
the package of Flutter is built first if it is not installed:

```sh
git clone https://github.com/rclenzi/freebsd-flutter
git clone https://github.com/rclenzi/freebsd-rustdesk
cd freebsd-rustdesk/net/rustdesk
make PORTSDIR=/usr/ports \
    OVERLAYS="$(realpath ../../../freebsd-flutter) $(realpath ../..)" package
```

The asset `rustdesk-1.5.5-dart.tar.xz` of the release `v1.5.5` of this
repository holds what the sources of RustDesk do not: the Dart packages and
the generated bridge between Dart and Rust.

## Making the extra sources

Get RustDesk 1.5.5 from git with its submodules, and apply the two patches that
change its list of Dart packages for Flutter 3.50.  `tools/rustdesk-bridge.sh`
needs `flutter_rust_bridge_codegen` and `cargo-expand` in the `PATH`, in the
versions that `.github/workflows/bridge.yml` of RustDesk names.

```sh
cd checkout
patch -p0 < .../net/rustdesk/files/patch-flutter_pubspec.yaml
patch -p0 < .../net/rustdesk/files/patch-flutter_pubspec.lock
.../tools/rustdesk-bridge.sh . /usr/local/lib/flutter
.../tools/rustdesk-dist.sh . /usr/local/lib/flutter \
    /tmp/rustdesk-1.5.5-dart.tar.xz
```

With the same versions of tar(1), xz(1), git and Dart the result is always the
same, so anybody can compare it with `distinfo`.

## How it works on FreeBSD

- Sessions, active users and the state of the seat come from ConsoleKit2
  through D-Bus, and processes from sysctl(3), instead of `loginctl`
  and `/proc`.
- The other side sees the platform as Linux, because it chooses the keyboard
  map by that name and other releases do not know FreeBSD.
- Copying and pasting files needs FUSE; the message of the package tells how to
  enable it.
- The graphics card compresses and decompresses the video with VA-API, through
  the FFmpeg of the ports.  The processor does it when the card cannot be used,
  for example because the user is not in the group `video`.
- The camera comes from webcamd(8), through the interface of Video4Linux.
- The command line of the program comes from sysctl(3): the standard library of
  Rust does not give it to a library, which is what RustDesk is.
- An rc(8) script for unattended access is included and disabled.  It also
  shows the login screen, on X11.  It is experimental: it was only tested in a
  virtual machine.

## Tested

- Between two complete sessions on one computer, on X11 and on GNOME with
  Wayland: mouse, keyboard, clipboard, files, sound, colors, and video from the
  graphics card and from the processor.
- Controlling a Windows computer, with the video in H.265.
- Between two sessions on X11: several monitors, the remote terminal, TCP
  tunnels, voice calls, recording, chat, two-factor authentication, a private
  server with its relay, and the whiteboard, which needs a compositor.
- Being controlled from a phone on GNOME with Wayland, and showing the camera.
- An Intel card, which compresses in H.264 and decompresses H.264 and H.265.
- The service, in a virtual machine with FreeBSD 15.2: sessions on X11 with
  Openbox and on Wayland with Sway, the start with the system, and logging in
  from the other side through the login screens of SDDM and LightDM.

Not tested: other versions of FreeBSD, other desktops, cards that are not from
Intel, connections from another network, and the service on a real computer.

## Credits

[RustDesk](https://github.com/rustdesk/rustdesk) is a work of its authors, who
do not support this port: report its problems here.  Part of the changes for
Flutter 3.50 come from the patches that RustDesk applies in its own builds.

## License

The files of this repository have the license in `LICENSE`.  The patches have the
license of the files that they change, which is the AGPLv3 for those of RustDesk.
