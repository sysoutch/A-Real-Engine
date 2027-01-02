A Real Engine for Linux
https://arealengine.com

Start the editor with ./real_editor
Put it into the menu of your desktop with ./menu.sh
(./menu.sh --remove takes it out again)

It runs on 64-bit systems from about 2022 on, such as Ubuntu 22.04 or newer. It
needs a graphics driver with Vulkan or OpenGL, and these libraries, which most
desktops have:

  Debian and Ubuntu   libasound2 (libasound2t64 on newer ones), libdbus-1-3,
                      libudev1, xdg-desktop-portal, curl
  Arch                alsa-lib, dbus, systemd-libs, xdg-desktop-portal, curl

Games with C# scripts also need the .NET SDK, version 10: https://dot.net

A new version: download it, and unpack it over this folder. Your projects are
in folders of their own and stay as they are.

Keep the files beside the editor. It exports your games with them:
  linux_player   what games for Linux run with
  players.json   which other players there are, for Windows, for browsers and with
                 fast JavaScript. The editor downloads each when you first export with it
  real_mcp       connects assistants
  licenses.txt   goes along with every game
