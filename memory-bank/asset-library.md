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
- Agreed with the owner on 2026-12-25, for everything marked "yes" below.
- Entries by others: CC0, CC BY or MIT. Nothing that forbids selling a game.

### What may go in (LIB-1, checked on 2026-12-25)

The generated models that the project had until 2026-12-25 were made with a local Hunyuan3D (told by the owner; which version is not noted, 2.0 and 2.1 say the same here). Its
license claims no rights in results, but section 5(c) allows using, showing and passing on results only outside the
European Union, the United Kingdom and South Korea. A library for everyone, given away as CC0, does not fit that.
This is a reading of the text, not advice of a lawyer.

Asked by the owner: is it fine once a model is remeshed, has a low-poly version, clean textures and repairs by hand? The text does not
say so. 5(c) also names "modify", and nothing says when a reworked result stops being one. So these stay a "no" for the
library. A model built anew by hand or from code, without the generated mesh or its textures, does not contain the result.

| What | In the library | Why |
| --- | --- | --- |
| Models written by our scripts: wall, basalt, basalt_wide, beach, cinder, floe, ice, ice_block (Coin rush), islets, lava, ruins, shore, slab, snowfield, stone, vent, volcano, gem, pickaxe | yes | Our own code |
| Trees, plants, cars, planes, ships, ground, paths, built-in shapes | yes | Our own code |
| Scripts, shaders, prefabs without generated models, interface parts, particles | yes | Our own work |
| Sounds and songs made by our scripts and the Beat Maker | yes, after a look at each | Our own, each file still has to be traced |
| Things and figures of `real_props`: crate, chest, barrel, drum, domino, torch, brazier, crab, raft, ruin, spikes, door, window, trunk, person, chaser with face, ice block, blocks, coin, hero, jetty, rock, with their low-poly versions | yes | Our own code, made anew from numbers on 2026-12-25 without anything of the generated models |
| Sprites of the platformer, letters of Glyph Mine | yes, without the next row | Pictures of the things above |
| Paintings behind the platformer (`crates/real_demos/paintings`: canopy, fern, mountains) | open | Generated pictures, not from Hunyuan3D |
| The old generated models, in commits and releases before 2026-12-25 | no | Hunyuan3D, see above. The history was not rewritten |
| Pictures from Qwen-Image | open | Apache 2.0, which has no limits by country and says nothing about results |

Ways to make them anew:
- **From code**, as with cars and ships: done for all of them with the crate `real_props`. New kinds go there. Nothing to ask
  anybody, and sizes and colors can be changed.
- **From a picture, built by code:** words, a picture from Qwen-Image, and an assistant that looks at it and writes the steps that
  build the model. Decided by the owner on 2026-12-25 as the way for new 3D models; pictures for 2D come straight from Qwen-Image. Keep the
  words, the picture and the script of each model, to show how it was made.
- **Not with TRELLIS or Step1X-3D:** TRELLIS itself is MIT, but it needs nvdiffrast, which may only be used for research and evaluation
  (section 3.3 of its license). Step1X-3D uses code of Hunyuan3D 2.0 for its textures. TripoSG (MIT, shapes without textures) may do for figures, with
  another program to cut out the background and without FlashVDM; not all of its parts were read.
- Hunyuan3D is not used for new models any more.

All of this counts for free releases too: the license names using, passing on and showing, not selling.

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

- Done on 2026-12-25: yes to the licenses, to the public repository `sysoutch/A-Real-Engine-Assets` (entries online since 2026-12-26) and
  to uploads of entries to it. The address `assets` points to the server.
- To do: deploy the website, then run `website\tools\assets_setup.ps1` once more. The server then fetches the library itself, every hour.
- Done too: `website\tools\assets_setup.ps1` gave the address its certificate (until 2027-03-25, certbot should renew it). Until the library is online, the address leads to the website.

## As built

- The builder is the editor: `--library <folder> [ids]` checks entries, takes pictures and writes `index.json`. Our entries come from `games/tools/library/build.py`.
- Files lie flat in `library/<id>/`, not in `models/`, `prefabs/` and so on. Existing files are never replaced.
- No turning clips, no 3D view and no "Open in the editor" yet.
- Horses need a version after 0.5.0, although their entries say 0.5.0. No version has both the tab and no horses, so nobody meets this in the editor, only with ZIP files.

## Not now

Payments, sellers, ratings, accounts, uploads in the browser. To be thought about again when people ask to sell: format, search and adding stay the same.
