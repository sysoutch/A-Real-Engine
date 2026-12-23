# The letters of Glyph Mine

`*.txt` is what the game is made of: pictures of letters, with a color for each. You
can change them in any text editor. Then run

```
python games/tools/glyph_mine/build.py
```

It writes the prefabs, scenes and sounds. Neither it nor the game needs URage Now. It
needs Python with Pillow and NumPy.

## Where they come from

1. `cargo run -p real_demos --example letter_pictures -- <photos>` takes pictures of
   3D models this repository already has: the hero of Coin rush, a chest, crates.
2. `python games/tools/glyph_mine/sheet.py sheet <photos> <folder>` puts them next to
   each other on one image, together with drawn stones, gems and the title. Each
   letter will cover 12 by 24 pixels of it.
3. The tool Image To Ascii of URage Now turns that image into text: 160 columns, letters
   "detailed". Saved as `sheet.letters`.
4. `python games/tools/glyph_mine/sheet.py cut <photos>` cuts the text into `*.txt`, and
   takes the color of each letter from the image.

What is made of a few letters only, such as spikes and dust, is written directly in
`games/tools/glyph_mine/prefabs.py`.
