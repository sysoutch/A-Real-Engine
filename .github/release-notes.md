## What is new in 0.4.1

**Starting on more computers**
- If the graphics driver crashes at the first start, the editor and finished games now try again by themselves, with Vulkan, DirectX 12 and OpenGL, and remember what worked
- If nothing works, a message says so, instead of a window that disappears
- What happened is written to a report in `%LOCALAPPDATA%\A Real Engine\reports`. Nothing is sent by itself
- Microsoft's runtime library (VCRUNTIME140.dll) is no longer needed. Export your games again, so that they profit too

**Kart preset**
- Players choose one of six kinds of cars in eight colors

**Known problem:** in tests on one computer, the demo Glyph Mine sometimes crashed in its third level. The cause is not found yet, and it has not come back in the last 275 test runs. If a game with Lua scripts closes by itself, please open an issue.

## Installing

The setup for Windows 10 and 11 is `a-real-engine-…-setup.exe` below. It installs for you alone, without an administrator, and adds A Real Engine to the Start menu. You can remove it again under Apps.

The setup is not signed yet. Windows may say that it does not know the publisher: choose "More info", then "Run anyway". The `.sha256` file has its checksum, and `licenses.txt` the licenses of the libraries in it.

Games to try in the browser, and the guides: https://arealengine.com

