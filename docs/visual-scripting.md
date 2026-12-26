# Scripts without code

A script can be made of nodes that you connect with the mouse. It does the same as
a script in [Lua](scripting.md), [JavaScript](javascript.md) or [C#](csharp.md), and
all of them can be used in one game.

![The editor with the tab Nodes, in which a new script moves the ball with the arrow keys](../website/img/docs/nodes.webp "A new script moves its object with the arrow keys.")

## A coin

Select an object that others can touch, press **Add script**, then **New script…**, and
choose **Nodes**. The tab **Nodes** opens. A new script moves its object with the arrow
keys, so for a coin press Ctrl+A and Delete first.

1. Click with the right mouse button where the first node shall be, type `touch` and
   press Enter. **When touched** is an event: this is where something begins.
2. Drag from the white arrow of the node into the empty space. The list shows what fits
   there. Type `play` and press Enter, and write `coin` into the field **Sound**.
3. Drag from the white arrow of **Play a sound** and choose **Remove an object**. Its
   field **Object** says *this object*, which is the coin.

[![The mouse makes a script of a few nodes: when touched, play a sound, remove an object](../website/clips/docs/nodes-by-mouse.webp "A coin that disappears with a sound.")](../website/clips/docs/nodes-by-mouse.mp4)

Press play, and the coin can be collected. The coin needs a collider that is a sensor, as
in the preset **Jump and run**. That preset can also be made of nodes from the start:
choose **Nodes** under **Scripts** when you make the project.

## White and colored wires

- **White wires** say what happens next. They begin at an event with a red title.
- **Colored wires** carry values, such as a number or a place. The color says what kind
  it is, and only what fits can be connected. A number also fits where a text is wanted.
- A socket without a wire has a field, in which you type the value. A socket for an object
  that is left empty means the object that the script is on.

| Color | Kind |
| --- | --- |
| Green | Number |
| Pink | Text |
| Orange | Yes or no |
| Yellow | A place, a direction or a size, with X, Y and Z |
| Blue | An object of the scene |
| Purple | A list |
| Gray | Anything |

## Finding a node

![The list of nodes with a field to search in, sorted by events, flow, logic, maths and more](../website/img/docs/nodes-list.webp "The list opens with the right mouse button, the space bar, or when a wire is let go.")

There is a node for every function that the other languages have, and some for what is
written with words there:

- **Events**: when it starts, every frame, when a key is pressed, when touched, when a
  button is clicked, again and again after some seconds, and more.
- **Flow**: if, repeat, for each in a list, only once, wait, one after the other, and
  **Change smoothly**, which leads something from one value to another in some seconds.
- **Logic**, **Maths**, **Places**, **Texts** and **Lists** work with values.
- **Finding a way** lets figures [walk around walls](walking.md): **Walk to** sends one off, and
  **When it arrives** goes on from there. **Tiles** changes the ground of a [2D level](2d.md).

What a node does is said below the list, and when the mouse is on its title.

## Variables and functions

Press the plus next to **Variables** for something that the script shall remember, such as
points. Drag its name into the graph to get or to change it. With **Show in the
inspector** each object can have a value of its own, like the speed of a new script.

A **function** is a part that is used in several places. It can take values and give one
back.

## While the game plays

[![While the game plays, wires light up and show their values](../website/clips/docs/nodes-live.webp "The player presses the right and the left arrow key.")](../website/clips/docs/nodes-live.mp4)

Open the tab while the game runs in the editor. What happens lights up, and each value
stands beside its socket. If several objects have the script, choose at the top which one
you see. Changes count at once, and the variables keep their values.

If something goes wrong, only that script stops. The node gets a red border, and below it
stands what is wrong. The console says it too, with a button that leads to the node. A loop
that never ends is stopped as well.

## Talking to other scripts

**Variable of another** and **Set variable of another** reach what a script made of
nodes on another object remembers. If several scripts there have a variable with the same name,
write the name of the script in front of it: `follow.active` is the variable `active` of
`follow.nodes.ron`.

**Send a message** calls a part of the scripts on another object, whatever they are written
in. The node **When told** with the same message hears it:

```lua
-- A coin in Lua tells a player made of nodes.
function Coin:on_touch(other)
	other:send("got_coin", 5)
end
```

**When told** with the message `got_coin` gives the 5 as **First**. The other way round, a
node that sends `open` calls `function Door:open()` in a Lua script.

## Let an AI write it

A script of nodes can also be written as Markdown: headings, bullets and simple formulas.
Any AI can write that, and you get nodes that you can go on with by mouse.

![A script as Markdown beside the nodes that were made of it](../website/img/docs/nodes-markdown.webp "The Markdown on the right became the nodes on the left.")

1. Open a script, press **As text** and choose **Markdown**. A new, empty script has the
   button **Let an AI write it** for this.
2. Press **Copy for an AI**. That copies how such a script is written, with all nodes there are,
   and with your script if it has one already.
3. Paste it into the AI of your choice, and say what the script should do.
4. Paste its answer into the editor and press **Make nodes**.

If the AI made something up, the lines that are wrong are listed below the text. Click one
to get there, or give the list back to the AI. Undo brings the old nodes back.

An [assistant](assistant.md) that is connected to the editor needs none of these steps: tell
it what you want, and the nodes appear.

This is what it looks like:

```markdown
# Door

## Variables
- needed: number = 3, shown
- coins: number = 0
- closed: place = [0, 0, 0]

## Opens once enough coins are found
- on message(message: "coin found")
  - coins += 1
  - if coins == needed
    - closed = this.position
    - audio.play(sound: "door")
    - glide(seconds: 1.5)
      - this.position = closed + [0, 3 * part, 0]
  - else
    - print(value: "Still missing: " + (needed - coins))
```

- A heading is the title of a frame. `## Variables` and `## Functions` list what the script
  has.
- A bullet at the margin says when something begins. The bullets inside of it happen one
  after the other, and what stands inside an `if` or a loop happens there.
- `name = value` changes a variable, or gives a name to a result that is needed later.
- The nodes are put in order anew, so their places are not kept. A frame without an event in
  it is not in the Markdown.

## Read it as code

![The same coin as nodes and as Lua next to each other](../website/img/docs/nodes-text.webp "The coin in Lua.")

**As text** shows the script in Lua or JavaScript, which is a good way to learn a language.
The disk saves it as a script of its own, if you want to go on in that language. There is no
way back from Lua or JavaScript to nodes, but there is one from Markdown.

## Keys and mouse

| Do | With |
| --- | --- |
| List of nodes | Right mouse button, or the space bar |
| Move the view | Drag with the middle or right mouse button |
| Closer and farther | Mouse wheel |
| Select several | Drag a frame around them, or click with Shift |
| Cut a wire | Click it with Alt, or select it and press Delete |
| Copy, cut, paste, duplicate | Ctrl+C, Ctrl+X, Ctrl+V, Ctrl+D |
| Undo and redo | Ctrl+Z, Ctrl+Y |
| Put in order | T |
| Show everything, or what is selected | F |
| A titled frame around the selected nodes | C |
| Move the selected nodes | Arrow keys |

## Good to know

- The script is a text file that ends in `.nodes.ron`, so git shows what changed.
- Games with nodes run on computers, phones and in browsers, like those in Lua.
- They are fast: a script of 500 nodes needs about 0.02 milliseconds per frame, and small
  scripts take less time than the same in Lua.
- An [assistant](assistant.md) can make and change them too, while you watch.
