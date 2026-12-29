# Building

Requires [Rust](https://rustup.rs) and MinGW-w64. Works on Windows and Linux.

```
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
cargo test
```

This makes `desktyle.exe` and `fondos.exe`. Put `fondos.exe` in a `modulos` folder next to `desktyle.exe`. Web wallpapers also need `WebView2Loader.dll` there, from [Microsoft.Web.WebView2](https://www.nuget.org/packages/Microsoft.Web.WebView2).

## Layout

Names in the code are in Spanish.

| Path | Contents |
|---|---|
| `src/` | Logic that does not depend on Windows |
| `src/win/` | Windows code: containers, widgets, taskbar, start menu, dock, settings |
| `src/fondos/` | Wallpaper module, a separate program |
| `dentro/` | Experimental Start button module, loaded into Explorer |
| `src/idioma.rs` | Spanish and English text |
