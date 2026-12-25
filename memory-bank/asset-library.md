# Plan: the asset library

Free things for games, which people and assistants find and add from within the
editor, and see at assets.arealengine.com. No shop, no accounts, no uploads at
first. Comes after version 0.5.0. Taskitty 205, tasks LIB-1 to LIB-8.

## What it is for

- Someone starts a project and has a tree, a chest, a sound and a door that opens within a minute, without leaving the editor.
- An assistant asked for "a camp by the lake" finds the parts itself and puts them in.
- Someone looks through it on the website, likes it, and tries the engine.

## What is in it at the start

About 60 entries from our own games: most exist already, in Coin rush, the presets, Gem digger, Meltdown and Glyph Mine.

| Kind | Examples | Comes with |
| --- | --- | --- |
| Models | crate, chest, barrel, torch, coin, hero, kart | low-poly version, collider |
| Prefabs that do something | door with a key, coin, moving platform, checkpoint, campfire, melt gun | their scripts and sounds |
| Materials and shaders | grounds, glass, liquid, cloth | their images |
| Sounds and music | steps, coin, splash, songs from the Beat Maker | |
| Interface parts, particles | buttons, health bar, sparks | |
| After 0.5.0 | tilesets, node scripts, creatures that find their way | |

Trees, cars, planes and ships need no files. The library shows them too, as entries that create the object with good numbers.

## How it works

- **An entry** is a folder with `entry.ron`: name, a line about it, kind, tags, author, license, version, the oldest engine
  that can use it, its files, and other entries it needs. Next to it lie its files, laid out as in a project
  (`models/chest.glb`, `prefabs/chest.prefab.ron`), and its pictures.
- **A builder** (`website/tools/library.py`) checks each entry, lets the engine take its pictures and a short turning clip in both
  styles, and writes `index.json` with size and SHA-256 of every file.
- **Plain files** on the own server, like the games. They live in a public repository of their own (`A-Real-Engine-Assets`), so
  this one stays small. If the server does not answer, the editor asks GitHub.
- **The editor** gets a tab "Library" beside Assets: search, kinds, pictures, details, "Add to project", or drag into the scene.
  It reads the index when the tab is first opened, never before, and sends nothing about the user. What was fetched stays on
  the computer and works without a connection.
- **Adding** copies the files into the project, with everything the entry needs, as one step of Undo. Existing files are never replaced: the
  same file is used again, another one with that name gets a new name and the prefab follows. Models, prefabs and scripts belong to the user from then on.
- **Credits** are kept: the project remembers what came from where, and an export writes them into its licenses file.
- **Assistants** get `library_search` and `library_add`.
- **The website** shows the same index: search, a page for each entry with pictures, clip, license and "Open in the editor" (a link that the
  installed editor knows), otherwise a download. A 3D view that can be turned loads the engine only after a click.

## Safety

- Only https, only from our two addresses, and each file must match its size and hash.
- Paths from the index may only lead into the folders of a project.
- Scripts are programs. An entry with scripts says so before it is added, and entries by others are read by us before they come in.

## Licenses

- Ours: CC0 for models, images, sounds and music (use it for anything, no need to name us), MIT for scripts and shaders.
- **First of all, to be checked:** models and images came from AI models through URage Now. Some of those have rules about where and for
  what results may be used. The model that made our 3D models is not written down here yet. What is not clearly allowed
  stays out or is made again with one that allows it. Things made from code, sounds and songs of our own are safe.
- Entries by others: CC0, CC BY or MIT. Nothing that forbids selling a game.

## Steps

| Step | What | Done when |
| --- | --- | --- |
| LIB-1 | Check licenses, list the first entries | Each entry has a clear yes or no |
| LIB-2 | Format, checker, builder, first 10 entries | `index.json` and pictures come out of one command |
| LIB-3 | Library tab in the editor, adding with all that belongs to it | A door with key is added by mouse and works |
| LIB-4 | Tools for assistants, credits in exports | An assistant builds a camp from the library |
| LIB-5 | The other entries, each looked at in both styles | About 60 entries |
| LIB-6 | Website, guide, links into the editor | Works on phone and computer |
| LIB-7 | Repository, server, address | Online, checked from outside |
| LIB-8 | Entries by others through pull requests | One came in that way |

LIB-1 to LIB-4 are useful on their own, with the files inside the installer. That is the first point to look at it and decide on.

## What the owner has to do

- Say yes to the licenses above.
- Allow the new public repository, and each upload.
- Add the address `assets` at the domain's DNS and run the script for the certificate. Until then `arealengine.com/assets` does the same.

## Not now

Payments, sellers, ratings, accounts, uploads in the browser. To be thought about again when people ask to sell: format, search and adding stay the same.
