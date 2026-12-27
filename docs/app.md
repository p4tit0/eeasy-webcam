# PC application

`eeasy-app` is a window over the same controls as the [`eeasy`](control.md)
tool: image settings, privacy, tracking, gestures, pan and tilt, and the saved
positions. It reads the camera every second, so changes made with the remote or
by gestures show up. It has no video preview: use any camera application.

The interface is in Portuguese.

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
