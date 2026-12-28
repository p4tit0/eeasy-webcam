# PC application

`eeasy-app` is a window over the same controls as the [`eeasy`](control.md)
tool. It reads the camera every second, so changes made with the remote or by
gestures show up. It has no video preview: use any camera application. The
colours follow the light or dark preference of the system.

The camera is moved with the on-screen stick, the arrow buttons or the keyboard:

| Key | Action |
| --- | --- |
| Arrows | tap: one step; hold: move |
| Home | face the front |
| 1, 2 | go to the first two saved positions |
| + and - | zoom |

The interface is in Portuguese or English, following the system; the Settings
page overrides it.

## What is kept on the camera

Up to 8 positions, each with a name and the zoom (the remote reaches the first
two), up to 6 named image presets, the action of each gesture and the overlays.
They work from any computer.

## Overlays

Up to 3 PNG, JPG, WebP or SVG pictures, drawn by the camera over the video, so
they show in every application. Choose a file, place it by dragging over the
16:9 frame, pick the anchor point and the width. It can be cropped, rotated,
mirrored and have its brightness, contrast, saturation, hue, sharpness and
temperature changed. Once on the video, changes are sent when a control is let
go. The original and the adjustments stay on the computer that sent it
(`~/.config/eeasy/pictures` or `%APPDATA%\eeasy\pictures`); other computers can
move, hide and remove the picture, not edit it.

On Linux, the Settings page can add the program to the application menu.

## Updates

When it starts, the application looks for a newer release on GitHub, installs it
if the signature matches [release.pub](../crates/app/release.pub), and offers to
restart. The Settings page turns this off, and can look on request. It only
updates the application, not the program on the camera.

A release has the tag `vX.Y.Z` and, for each system, the program and its
signature made with the tag as trusted comment:

```sh
rsign sign -s release.key -t v0.3.0 -x eeasy-app-linux-x86_64.minisig eeasy-app-linux-x86_64
```

## Linux

```sh
cargo run --release -p eeasy-app
cargo install --path crates/app    # installs eeasy-app
```

If it cannot open the camera, see the permissions in [control.md](control.md).

## Windows

`scripts/build-windows.sh` cross compiles `eeasy-app.exe` and `eeasy.exe` on
Linux with Docker, into `target/windows/x86_64-pc-windows-gnu/release/`. They
need no installation. Not yet tested on Windows.
