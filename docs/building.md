# Building

Requires Windows and [Rust](https://rustup.rs).

```
cargo build --release
cargo test
```

Rename `target\release\parcela.exe` to `Desktyle.exe` and put `fondos.exe` in a `modulos` folder next to it. Web wallpapers also need `WebView2Loader.dll` there, from [Microsoft.Web.WebView2](https://www.nuget.org/packages/Microsoft.Web.WebView2).

## Layout

Names in the code are in Spanish. `parcela` was the project's first name.

| Path | Contents |
|---|---|
| `src/` | Logic that does not depend on Windows |
| `src/win/` | Windows code: containers, widgets, taskbar, start menu, dock, settings |
| `src/fondos/` | Wallpaper module, a separate program |
| `dentro/` | Experimental Start button module, loaded into Explorer |
| `src/idioma.rs` | Spanish and English text |
