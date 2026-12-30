# Guide

Open **Customize** from the Desktyle icon next to the clock. **Help**, inside it, shows every feature.

After installing, **Containers**, **Widgets** (a clock), **Wallpapers** and **Icons** are on, and Desktyle starts with Windows. Turn on the rest in **Modules**.

## Containers

| To | Do this |
|---|---|
| Move or resize | Drag the title or the edges |
| Collapse | Double-click the title |
| Create one | Right-click a container > Draw a new container |
| Show a folder | Right-click > Add a live folder |
| Make tabs | Drag one title onto another |
| Search | Magnifier in the title |
| Take an icon out | Drag it outside the container |
| Resize icons | Ctrl + wheel |

Files stay in your desktop folder. Dropping something onto a folder, a live folder or the Recycle Bin does move the file.

### Rules

Each container can collect files by category, file type or name. Separate patterns with commas:

- `invoice`: the name contains it
- `*.pdf`: the name matches
- `!draft`: exclude

Files you place by hand ignore the rules.

## Colors

**General look** sets the theme and colors for everything. Hover, press and selection use Windows blue. To use the accent color instead, turn off **Press and select in Windows blue**.

## Shortcuts

| Keys | Action |
|---|---|
| Ctrl + Alt + H | Hide or show everything |
| Ctrl + Alt + Space | Bring to front |
| Ctrl + Alt + E | Switch scene |
| Ctrl + Alt + P | Private mode |
| Ctrl + Alt + M | Start menu |
| Ctrl + Z | Undo, in Customize |

## Mail

Works with Gmail, iCloud, Yahoo and other IMAP servers. Hotmail and Outlook are not supported yet.

Use an app password, not your own ([create one for Gmail](https://myaccount.google.com/apppasswords)). Windows stores it in Credential Manager. Only sender, subject and date are read.

## Music

Shows what is playing in any app (Spotify, YouTube, Metrolist, VLC, browsers) or plays your own folder. Turn the mouse wheel over it to change the volume. **Real bass and treble** reads the system audio, and some antivirus programs report that as microphone use. It is off by default.

## Wallpapers

Wallpaper Engine scenes need Wallpaper Engine installed, but not running. Texts, clocks, rigged characters and scripts in scenes are not supported.

Web wallpapers need `modulos\WebView2Loader.dll`, which the installer includes.

## Start menu

Search finds programs and Windows settings. You can turn the settings off in **Customize > Start menu**.

The phone panel shows your phone next to the menu. It needs Phone Link and is off by default.

## Taskbar

Desktyle hides the Windows taskbar and restores it on exit. Right-click an empty area > **Back to the Windows taskbar** to switch back.

The same menu has **Transparent bar**. Colors, text and icon spacing are in **Customize > Taskbar**.

## Files

The program installs to `%LOCALAPPDATA%\Programs\Desktyle` unless you pick another folder.

`%APPDATA%\Desktyle` holds `desktyle.toml` (settings) and `copias` (backups).

## Troubleshooting

- **Desktop icons missing**: run `Desktyle.exe --restaurar-iconos`
- **Windows taskbar missing**: open Desktyle again, or restart Explorer from Task Manager
