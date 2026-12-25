# The letters of Glyph Mine

`*.txt` is what the game is made of: pictures of letters, with a color for each. You
can change them in any text editor. Then run

```
python games/tools/glyph_mine/build.py
```

It writes the prefabs, scenes and sounds. It needs Python with Pillow and NumPy.

## Where they come from

1. `cargo run -p real_demos --example letter_pictures -- <photos>` takes pictures of
   3D models that the engine makes from numbers: the hero of Coin rush, a chest, crates.
2. `python games/tools/glyph_mine/sheet.py <photos>` puts them next to each other on one
   image, together with drawn stones, gems and the title. Each letter covers 12 by 24
   pixels of it. How light such a place is picks the letter, and its color is the color
   there. That becomes `*.txt`.

What is made of a few letters only, such as spikes and dust, is written directly in
`games/tools/glyph_mine/prefabs.py`.
