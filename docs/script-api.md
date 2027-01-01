# Script functions

Made by `cargo run -p real_runtime --example script_api`. See [scripting](scripting.md)
for how to write scripts. Arguments in brackets can be left out.

## Functions

- `find(name)`: The object with this name, or nil
- `find_all(name)`: A list of all objects with this name
- `find_with(component)`: A list of all objects that have a component, such as `"Camera"`
- `platform()`: What the game runs on: `"windows"`, `"macos"`, `"linux"`, `"android"`, `"ios"` or `"web"`
- `quit()`: Ends the game
- `restart()`: Ends the game and starts it again, for settings that only count from the start on. In a browser the page loads anew. Does nothing in the editor
- `spawn(what, [position], [rotation])`: Adds an object: the name of a prefab, or a table of components such as `{ name = "Box", MeshRenderer = {} }`
- `actions.controls(action, [player])`: The keys and buttons of an action, as this player has them: a list of tables with `control`, `text` for the screen, `part`, `schemes` and `changed`
- `actions.devices([player])`: Connected devices, or those that one player uses: a list of tables with `id`, `kind`, such as `"gamepad"`, and `name`
- `actions.disable(map, [player])`: Turns a map of actions off. What was held in it is let go
- `actions.enable(map, [player])`: Turns a map of actions on, such as `"Player"`, for one player or for all
- `actions.enable_action(action, on, [player])`: Turns a single action on or off, such as a jump that the player has not learned yet
- `actions.held(action, [player])`: Whether the player uses an action now, such as `"Sprint"`
- `actions.is_enabled(map, [player])`: Whether a map of actions is on
- `actions.is_rebinding()`: Whether the game waits for a new key or button now
- `actions.last_value(action, [player])`: The same as actions.value, one picture earlier
- `actions.last_vector(action, [player])`: The same as actions.vector, one picture earlier
- `actions.leave(player)`: Takes a player out of the game. Their devices are free again
- `actions.list([map])`: All actions, or those of one map, for a settings menu: a list of tables with `name`, `map`, `path`, `about` and `kind`, which is `"button"`, `"value"` or `"pass through"`
- `actions.load([player])`: Brings back what actions.save kept, for a menu that can be left without saving
- `actions.pair(player, device)`: Gives a device, by its id, to a player. Nobody else has it then, unless the settings let devices be shared
- `actions.performed(action, [player])`: Whether an action did what it is for: a button was pressed, held long enough or tapped, or a value changed
- `actions.players()`: The numbers of all players. The first one is 1
- `actions.pressed(action, [player])`: Whether the player just began to use an action, such as `"Jump"`. The Input tab of the editor says which key, button or finger that is. For an action that has to be held or tapped, it is the moment when that is done
- `actions.prompt(action, [player])`: What to write on the screen for an action, for the devices that the player uses now: `"Space"`, `"A"` or `"W A S D"`
- `actions.rebind(action, [options])`: Waits for the next key or button of the player and gives it to an action. Until then nothing else hears it. How it ended is in actions.rebound, and scripts hear `on_input`. Options: `part` for one of several keys, such as `"up"` of `"Move"`, `scheme`, `player`, `cancel`, the control that ends it (`"keyboard/escape"`), `seconds` (8), and `on_conflict`, when another action has the control: `"warn"`, `"refuse"`, `"allow"` or `"swap"`
- `actions.rebound()`: How the choice of a new key ended, in the frame in which it did, else nil: a table with `action`, `result` (`"bound"`, `"refused"`, `"canceled"` or `"timed out"`), `control`, `text` for the screen, and `conflicts`, other actions that use it
- `actions.released(action, [player])`: Whether the player just stopped using an action
- `actions.report(control, value)`: Moves a control as if a device had done it, such as `"touch/jump"` or one of a device of your own: `actions.report("wheel/angle", 0.5)`. The value is a number, true or false, or a direction, and stays until the next one
- `actions.reset([action], [player])`: Back to the keys that the game came with, for one action or for all
- `actions.save([player])`: Keeps the keys and settings that a player chose. The next time they are there by themselves
- `actions.scheme([player])`: Which devices the player uses now, by the name of the control scheme: `"Keyboard and mouse"`, `"Gamepad"` or `"Touch"`. Nil before anything was used
- `actions.schemes()`: The names of all control schemes
- `actions.sensitivity(action, [player])`: How strongly movements of an action count for this player: a table with `amount`, normally 1, `invert_x` and `invert_y`
- `actions.set_control(action, control, [options])`: Gives an action a key or button at once: `actions.set_control("Jump", "keyboard/j")`. An empty text takes it away. Options: `part`, `scheme` and `player`
- `actions.set_enabled(on)`: Whether actions work at all, for a film between two levels. Turned off, everything that was held is let go
- `actions.set_scheme([scheme], [player])`: Uses only the keys and buttons of one control scheme. Without a name, the device used last decides again
- `actions.set_sensitivity(action, amount, [options])`: How strongly movements of an action count: 2 turns the camera twice as fast. Options: `invert_x`, `invert_y` and `player`. What is left out stays
- `actions.start_joining([most])`: Whoever presses a button on a device that nobody has joins the game with it, until there are `most` (4) players. The first one is player 1. Scripts hear `on_input`
- `actions.stop_joining()`: From now on nobody else joins. A player who is alone gets all devices
- `actions.stop_rebinding()`: Ends the waiting for a new key without a change
- `actions.switch_to(map, [player])`: Turns a map on and the others for the game off, such as from `"Player"` to `"Vehicle"`. Those for menus stay as they are
- `actions.value(action, [player])`: How far an action is used, as a number: 0 or 1 for a button, and between them for a trigger
- `actions.vector(action, [player])`: The direction of an action, such as `"Move"`: X is right and Y is up or forward, at most 1 long. For `"Look"` it is how far to turn for this frame
- `audio.music(sound, [options])`: Plays music instead of the current one. Options: `volume`, `fade` in seconds and `loop`
- `audio.play(sound, [options])`: Plays a sound. Options: `volume`, `pitch`, `variation` (random pitch), `pan` and `position` in the world
- `audio.set_volume(group, volume)`: 0 to 1 for `"music"`, `"effects"`, `"voice"` or `"interface"`
- `audio.stop_music([fade])`: Ends the music, fading out over some seconds
- `camera.draw(name)`: Lets a camera that draws into an image do that again, for those that do it only once. The name is that of its `CameraPicture`
- `camera.mouse()`: Where the mouse is in a 2D world
- `camera.pixels()`: How many pixels wide and high the picture is, as X and Y. For places such as `input.cursor`
- `camera.ray([pixels])`: What the camera sees at a place on screen, or under the mouse: a table with `origin` and `direction`
- `display.full_screen()`: Whether the game fills the whole screen now. The player can change that too, with F11, Alt+Enter or in a browser with Escape
- `display.set_full_screen(on)`: Shows the game on the whole screen, or in its window again, for example from a settings menu. Browsers allow it only right after a click or a key
- `input.axis(negative, positive)`: -1, 0 or 1 from two keys
- `input.cursor()`: The mouse position in pixels from the top left
- `input.direction()`: Where the player wants to go, from WASD, the arrow keys or the left stick. X is right, Y is up, and the length is at most 1
- `input.dragged()`: How far a finger was dragged over the game since the last frame, for looking around. The picture counts as 720 high, or as 720 wide if it is higher than wide. Fingers on a button do not count
- `input.fix_mouse_jumps(on)`: Whether false jumps of the mouse are left out, which browsers report now and then. The project's settings say how a game starts: on, unless changed. For a setting in the game's menu
- `input.key(name)`: Whether a key is held down, such as `"a"`, `"space"` or `"left"`
- `input.key_pressed(name)`: Whether a key was just pressed
- `input.key_released(name)`: Whether a key was just let go
- `input.lock_mouse(locked)`: Hides the mouse and keeps it in the window, for looking around
- `input.mouse(button)`: Whether a mouse button is held down: `"left"`, `"right"` or `"middle"`
- `input.mouse_locked()`: Whether the game holds the mouse now. In a browser Escape takes it away without a key press, and so does another window: a good moment for a pause menu
- `input.mouse_moved()`: How far the mouse moved since the last frame
- `input.mouse_pressed(button)`: Whether a mouse button was just pressed
- `input.mouse_released(button)`: Whether a mouse button was just let go
- `input.pad(button)`: Whether a gamepad button is held down, such as `"a"`, `"start"` or `"left trigger"`
- `input.pad_axis(axis)`: A gamepad stick from -1 to 1: `"left x"`, `"left y"`, `"right x"` or `"right y"`
- `input.pad_pressed(button)`: Whether a gamepad button was just pressed
- `input.scroll()`: How far the mouse wheel turned since the last frame
- `input.touch()`: Whether the player uses fingers: on a phone or tablet, or after touching the screen. For hints that name the right controls
- `loading.is_ready(name)`: Whether a scene, a prefab, a model or an image is loaded with everything in it. Until then it can be used already, but it is not shown, or only parts of it
- `loading.progress([name])`: How much of a scene, a prefab, a model or an image is loaded, from 0 to 1. Without a name, how much of the whole game
- `loading.start(name)`: Loads a scene, a prefab, a model or an image before all others, because the game needs it soon
- `material.get(material, name)`: A value of a material's shader file
- `material.set(material, name, [value])`: Changes a value of a material's shader file for everything that has the material, until the game ends: `material.set("glass", "tint", "#c2410c")`. Without a value it is as the shader file says
- `melt.blast(place, radius, [power], [toss])`: Cuts a glowing crater into everything Meltable around a place at once. With a direction in `toss`, such as `hit.normal * 6`, hot pieces fly off at that speed. Gives whether anything was there
- `melt.gone(object)`: How much of a Meltable object is gone, from 0 to 1
- `melt.heat(place, radius, heat, [to], [share])`: Heats everything Meltable around a place, or along a line to a second place, where `share` of the heat arrives, from 0 to 1. Rock softens at 1.5 and nothing gets hotter than 3. For something that goes on, multiply the heat with the seconds that passed. Gives whether anything was there
- `melt.is_hot([object])`: Whether an object still glows somewhere, or anything at all
- `melt.ray(origin, direction, [distance])`: The first Meltable thing in a direction, seen through its holes, or nil: a table with `object`, `point`, `normal` and `distance`
- `melt.reset([object])`: Makes an object whole and cold again, or everything
- `melt.temperature(place)`: How hot a Meltable thing is at a place: 0 is cold, rock softens at 1.5, 3 is white hot
- `nav.nearest(place, [distance], [options])`: The closest place where a figure can stand, at most `distance` (5) meters away, or nil. The options are those of nav.path
- `nav.path(from, to, [options])`: The way from one place to another around everything solid, or nil if there is no ground close to one of them: a table with `points`, the corners from start to end, `length` in meters, and `complete`, which is false when the way ends as close as one gets. Options say for whom: `agent`, an object with a NavAgent, or `radius`, `height` and `step`. Without them, it is for the first NavAgent of the scene
- `nav.random(place, [distance], [options])`: Some place that can be reached from another one, at most `distance` (10) meters away, or nil. For figures that wander about. The options are those of nav.path
- `nav.ray(from, to, [options])`: Walks straight from one place towards another and gives where a wall or an edge stops it, or nil if nothing does. The options are those of nav.path
- `nav.ready()`: Whether everything is worked out. After changes, that takes a moment, and until then figures walk by what was there before
- `net.address()`: The address of this computer in its own network, such as "192.168.1.20". Others there can join with it as `lobby`. Empty in browsers
- `net.code()`: The code with which others join, or empty text
- `net.host([options])`: Opens this game for others, who join with a code. This computer is the host then and decides what happens. Once it is open, `on_net("hosting", 1, code)` tells the code. Options: `name` of this player, `players` that can take part (8), `lobby`, the address of the server where players find each other, if it is not that of the project's settings, and `relay_only`, whether everything goes over a relay (TURN), so that others never learn the address of this computer. Usually that is as in the project's settings, and the lobby has to hand out a relay. Without any lobby, this computer is the lobby, for players in the same network
- `net.is_host()`: Whether this computer decides what happens: that of the host, and always while nobody plays together. So a game can be written once for both
- `net.join([code], [options])`: Joins the game of somebody else, whose scene is shown then. `on_net("joined", player)` tells when that is done, and `on_net("ended", 0, reason)` if it does not work. Without a code, it is the newest open game in the same network. Options: `name` of this player, `lobby` and `relay_only`, as in net.host. Without a server, `lobby` is the address of the host, which `net.address()` says there
- `net.kick(player, [reason])`: Sends a player away. Only the host can do that
- `net.leave()`: Ends playing together from this side. If this computer is the host, it ends for all
- `net.player()`: The number of the player at this computer. The host is 1, also while nobody plays together
- `net.players()`: All who play together: a list of tables with `id`, the number of the player, `name`, and `ping`, how many seconds a message takes to the host and back
- `net.set_open(open)`: Whether others can still join the game of this host, such as only before a round begins
- `net.simulate(delay, [jitter], [loss])`: Makes the network worse, to try how the game feels with a bad one: seconds that everything from this computer comes later, up to how many more by chance, and which part gets lost, from 0 to 1. Does nothing in browsers, which have tools of their own for it
- `net.state()`: How it stands with playing together: "off", "connecting", "hosting" or "joined"
- `particles.play(effect, place, [options])`: Shows `"fire"`, `"embers"`, `"smoke"`, `"sparks"`, `"explosion"`, `"snow"`, `"rain"`, `"splash"`, `"magic"`, `"glitter"`, `"confetti"` or `"dust"` once. Options: `scale`
- `physics.at(place)`: A list of the objects with a collider around a point, for example under the mouse
- `physics.near(place, radius, [ignore])`: A list of the objects with a collider that reach into a ball or circle
- `physics.overlap(what, place, [options])`: A list of the objects with a collider that reach into a ball or a box. `what` is the radius of a ball or the size of a box. Options: `rotation`, `mask`, `sensors` and `ignore`
- `physics.raycast(origin, direction, [distance], [ignore])`: The first thing in a direction, or nil: a table with `object`, `point`, `normal` and `distance`
- `physics.raycast_all(origin, direction, [options])`: Everything in a direction, nearest first: a list of tables with `object`, `collider`, `point`, `normal` and `distance`. The collider is a part of the object, or the object itself. Options: `distance`, `mask` (the layers of colliders), `sensors` and `ignore`
- `physics.set_gravity(gravity)`: Normally `vec(0, -9.81, 0)`. Use `vec()` for a game seen from above
- `physics.sweep(what, place, direction, [options])`: Moves a ball or a box and gives the first thing it bumps into, or nil: a table as in `physics.raycast_all`. `what` is the radius of a ball or the size of a box. Options: `rotation`, `distance`, `mask`, `sensors` and `ignore`
- `quality.auto(on)`: With `true` the picture gets cheaper by itself when the game stays below 50 pictures a second: first a 3D picture is drawn smaller, and larger again when there is room, then the quality steps down. It never steps up by itself, except on phones and tablets: there it starts low and goes up while the game is fast
- `quality.frame_limit()`: How many pictures a second the game draws at most, 0 for as many as the display shows
- `quality.get()`: How much the picture may cost on this computer: `"lowest"`, `"low"`, `"medium"`, `"high"` or `"ultra"`
- `quality.graphics()`: The graphics library that draws the game now: `"vulkan"`, `"directx"`, `"opengl"` or `"metal"`, in browsers `"webgpu"` or `"webgl"`. Empty while the game plays in the editor
- `quality.graphics_choices()`: The graphics libraries that a player can choose from here, for a line in the game's settings: on Windows `"auto"`, `"vulkan"`, `"directx"` and `"opengl"`, in browsers `"webgpu"` and `"webgl"`. Empty where there is no choice, as in the editor
- `quality.is_auto()`: Whether the quality steps down by itself
- `quality.is_resting()`: Whether a script said that the game is paused, with `quality.set_resting`
- `quality.part(part)`: How fine one part of the picture is: `"off"`, `"low"`, `"medium"`, `"high"` or `"ultra"`. The parts are resolution, antialiasing, shadows, water, snow, plants, ground, soft edges, corner shade, glow, reflections, clouds and models
- `quality.paused_frame_limit()`: How many pictures a second a paused game draws at most, 0 for as many as otherwise
- `quality.resolution()`: How much of the window's width and height is drawn now: 1 is all of it. Texts and buttons are always drawn in full
- `quality.set(name)`: Changes the quality to `"lowest"`, `"low"`, `"medium"`, `"high"` or `"ultra"`, for example from a settings menu
- `quality.set_frame_limit(most)`: Draws at most about so many pictures a second, such as 30, 60 or 120: the nearest rate at which each stays on the display equally long, so 72 at 144 Hz. Saves power and keeps a computer or phone cool. 0 is as many as the display shows, or as the computer can after `quality.set_wait_for_display(false)`. The project's settings say what a game starts with
- `quality.set_graphics(name)`: Asks for one of `quality.graphics_choices`. It is kept and counts from the next start on, so offer `restart()` with it. If it does not work on the computer, the game starts with another one and forgets the wish
- `quality.set_part(part, name)`: Sets one part of the picture on its own, such as `"shadows"` to `"low"`. With `"auto"` it goes with the quality again
- `quality.set_paused_frame_limit(most)`: Draws at most so many pictures a second while the game is paused, such as 30: after `time.set_speed(0)`, or while `quality.set_resting(true)` counts. A still picture behind a menu needs no more, and the computer stays cool. 0 is as many as otherwise
- `quality.set_resolution(share)`: Draws so much of the window's width and height, from 0.25 to 2: `0.5` is faster and softer, `1` is every pixel, and `2` draws twice as many each way and shrinks them, which smooths everything (known as *supersampling*) and costs the most. 0 goes with the quality again
- `quality.set_resting(on)`: Tells the engine that the game is paused or shows a still menu, though its time goes on. Then the limit for paused games counts. Not needed after `time.set_speed(0)`
- `quality.set_wait_for_display(on)`: With `false`, pictures are shown at once instead of waiting for the display (V-Sync off): as many as the computer can, up to the frame limit, and the mouse is answered sooner. Fast movement can then show a horizontal tear. Browsers always wait
- `quality.textures(size)`: How large the images on models are: `"full"`, `"half"`, `"quarter"`, or `"auto"` to go with the quality. Smaller ones need less memory. Can change while the game runs
- `quality.wait_for_display()`: Whether each picture waits for the display to begin its next turn, known as *vertical sync* or V-Sync
- `quality.wanted_graphics()`: The graphics library that was asked for with `quality.set_graphics`. Until the game starts again, `quality.graphics` can be another
- `save.read(name)`: What save.write kept under this name, or nil
- `save.write(name, value)`: Keeps a value for the next time the game is played: a number, text, true or false, a vector or a table of them. nil forgets it. The name is made of letters, digits, - and _
- `scene.add(name, [position])`: Adds everything in another scene to this one, which goes on, and gives a list of its objects that are in no other. The sky stays that of this scene. Their scripts start with the next picture
- `scene.load(name)`: Leaves this scene and shows another one. If that is not loaded yet, this scene goes on until it is
- `scene.name()`: The name of the scene that is shown
- `scene.names()`: The names of all scenes of the game, for example for a choice of levels
- `scene.restart()`: Starts this scene again
- `sky.set(name)`: Gives the game a ready-made sky and turns its sun to suit: Clear, Fair, Overcast, Storm, Golden hour, Sunset, Night, Aurora or Candy
- `style.get()`: How the game is drawn: `"stylized"`, `"low poly"` or `"pixel art"`
- `style.is_ascii()`: Whether the picture is made of colored letters
- `style.is_fake_3d()`: Whether objects with a fake 3D version show that instead of their model
- `style.set(name)`: Draws the whole game `"stylized"`, `"low poly"` with flat facets and plain colors, or in 2D `"pixel art"` with the images whose names end with `_pixel`
- `style.set_ascii(on)`: Shows the whole game as colored letters, whatever its style is. The interface stays as it is
- `style.set_fake_3d(on)`: Shows the fake 3D version of all objects that have one, or their models again. The editor makes them for a whole scene
- `terrain.add(place, radius, [kind], [rough])`: Adds a ball of ground. `kind` is "auto", "grass", "sand", "rock", "earth" or "bare". Gives how many cubic meters were added
- `terrain.changes()`: Everything that was dug, added and painted since the scene started, as text. Keep it with save.write
- `terrain.depth(place)`: How many meters a place is inside the ground, negative outside, or nil without a Terrain. Only exact close to the surface
- `terrain.dig(place, radius, [rough])`: Digs a ball out of the ground of a Terrain. `rough`, 0 to 1, makes the walls uneven. Gives how many cubic meters went away, 0 when nothing was there
- `terrain.flatten(place, radius, [seconds])`: Brings the ground around a place to its height, as a brush does that is held there for some seconds (0.25)
- `terrain.floor(place)`: The height of the first floor below a place, also inside of caves, or nil
- `terrain.is_solid(place)`: Whether a place is inside the ground
- `terrain.kind(place)`: What the ground is painted with there: "auto", "grass", "sand", "rock", "earth" or "bare" for what was dug free. Nil where no ground is
- `terrain.paint(place, radius, kind)`: Changes what the ground around a place is made of, without its shape. "auto" lets height and slope decide again
- `terrain.reset()`: Undoes everything that was dug, added and painted since the scene started
- `terrain.restore(changes)`: Brings back what terrain.changes gave
- `terrain.smooth(place, radius, [seconds])`: Takes bumps and edges away, as a brush does that is held there for some seconds (0.25)
- `terrain.tunnel(from, to, radius, [rough])`: Digs a round tunnel between two places. Gives how many cubic meters went away
- `tiles.center(place)`: The middle of the tile at a place, also where none is, or nil without a Tilemap
- `tiles.changes()`: Everything that scripts changed about the tiles since the scene started, as text. Keep it with save.write
- `tiles.fill(from, to, tile, [layer])`: Puts a tile into every place between two corners. Nil takes them away. Gives how many changed
- `tiles.find(tile, [layer])`: The middle of every tile with this name, however it is turned. For coins, doors and enemies that are painted into the level
- `tiles.get(place, [layer])`: The name of the tile of a Tilemap at a place, such as "grass" or "slope, mirrored", or nil. Without a layer it is the one in front
- `tiles.is_solid(place)`: Whether figures cannot go there because of a tile
- `tiles.remove(place, [radius], [layer])`: Takes away the tile there, or all whose middle is not farther away than the radius. Without a layer it is from all that figures touch. Gives how many went away
- `tiles.reset()`: Undoes everything that scripts changed about the tiles since the scene started
- `tiles.restore(changes)`: Brings back what tiles.changes gave
- `tiles.set(place, tile, [layer])`: Puts a tile there, by its name in the tileset. "slope, mirrored", "slope, turned" and "slope, upside down" turn it. Nil takes it away. Without a layer it goes into the one that figures stand on. Gives whether anything changed
- `tiles.size()`: How wide and high a tile is in the world, or nil without a Tilemap
- `time.delta()`: Seconds since the last frame
- `time.now()`: Seconds since the game started
- `time.set_speed(speed)`: 1 is normal, 0.5 is slow motion, 0 stops everything
- `ui.focus([object])`: Chooses a button or slider for the arrow keys and gamepads, or none
- `ui.hovered()`: Whether the mouse is over a part of the interface, so that a click is not meant for the world behind it
- `ui.size()`: How many units wide and high the screen is, as X and Y. The shorter side always has 720. For menus that look different on wide and on high screens
- `ui.theme([name], [changes])`: Changes the theme of the whole interface: `ui.theme("Candy")`, or only some of it: `ui.theme(nil, { corner = 20 })`. The names are Midnight, Daylight, Candy, Terminal, Parchment and Contrast, and the fields those of a UiTheme
- `water.height(place)`: How high the surface of the water at a place is right now, with its waves, or nil where there is no water. For boats and swimmers

## Properties of objects

- `object.active`: Whether the object takes part in the game, with everything inside. If `false`, it is neither seen, heard nor touched, its scripts rest, and `find` does not find it
- `object.air_speed (read only)`: How fast an object with PlanePhysics flies, in meters per second
- `object.animation (read only)`: The name of the animation or state that is shown, or nil
- `object.animations (read only)`: A list of the names that `play` knows
- `object.arrived (read only)`: Whether an object with a NavAgent came to its goal
- `object.bank (read only)`: How far an object with PlanePhysics leans to the right, in degrees
- `object.car_speed (read only)`: How fast an object with CarPhysics drives, in meters per second. Below zero when it backs up
- `object.children (read only)`: A list of the objects that belong to it
- `object.choice`: Which option of a UiChoice is chosen, counted from 0
- `object.climb (read only)`: How fast an object with PlanePhysics gets higher, in meters per second. Below zero when it sinks
- `object.climbing (read only)`: Whether an object with `Climbing` holds on to something with `Climbable`
- `object.enabled`: Whether a UiButton can be pressed
- `object.focused (read only)`: Whether keys or a gamepad chose this button or slider
- `object.forward (read only)`: Where it looks, with a length of 1
- `object.grounded (read only)`: Whether an object with a CharacterController stands on something, or one with CarPhysics or PlanePhysics on its wheels
- `object.held (read only)`: Whether the mouse or a finger holds this button or slider down
- `object.held_at (read only)`: Where the finger or the mouse is that holds this button, seen from its middle: X to the right and Y up, with 1 at its edges and more outside, or nil when nothing holds it. For a stick on a touch screen
- `object.held_over (read only)`: The button or slider that the finger or the mouse is on while it holds this one, or nil. For pulling something onto another button
- `object.hovered (read only)`: Whether the mouse is over this button or slider, or keys or a gamepad chose it. For buttons that show it in their own way
- `object.icon`: The name of a UiIcon, such as `"heart"`, or `""` for none
- `object.is_mine (read only)`: Whether this computer moves the object and decides about it. Always true while nobody plays together. Scripts that move something ask this first
- `object.mass (read only)`: The mass in kilograms, or nil without a RigidBody
- `object.name`: The name from the editor
- `object.on`: Whether a UiToggle, such as a switch, a checkbox or a tab, is on
- `object.opacity`: 0 to 1, for an interface element and everything inside
- `object.parent`: The object it belongs to, or nil
- `object.picture`: Which picture of a Text2d is shown, counted from 0, if its text holds several
- `object.player`: The number of the player that an object with Networked belongs to, normally 1, the host. Only the host can change it. That player's computer moves the object then
- `object.playing (read only)`: Whether the object's AudioSource makes a sound now
- `object.position`: The place inside its parent. Change it as a whole: writing to `position.x` only changes a copy
- `object.riding (read only)`: What an object rides, or nil
- `object.right (read only)`: The direction to its right, with a length of 1
- `object.rotation`: The rotation in degrees around X, Y and Z
- `object.scale`: The size along X, Y and Z
- `object.scroll`: How many units a UiScroll was moved
- `object.sliding (read only)`: How much the tires of an object with CarPhysics slide, from 0 to 1
- `object.spin`: The turning speed in degrees per second around X, Y and Z
- `object.stalled (read only)`: How far the wings of an object with PlanePhysics have lost the air, from 0 to 1. It is too slow, or its nose is too high
- `object.swimming (read only)`: Whether an object with `Swimming` is in water that is deep enough to swim. Its velocity then moves it up and down too
- `object.text`: What a UiText or a Text2d says
- `object.up (read only)`: The direction above it, with a length of 1
- `object.value`: How full a UiBar is, from 0 to 1
- `object.velocity`: The speed in meters per second along X, Y and Z
- `object.visible`: Whether an interface element and everything inside is shown
- `object.walking (read only)`: Whether an object with a NavAgent is on its way to a goal
- `object.way_left (read only)`: How many meters an object with a NavAgent still has to walk
- `object.world_position`: The place in the world, whatever its parent is
- `object.writing`: Whether the player writes in this UiField

## Functions of objects

- `object:animate(value, number)`: Sets a value that the rules in AnimationStates ask about. `speed`, `rise` and `grounded` are set by the engine if the object moves with physics
- `object:copy([position], [rotation])`: Adds another object like this one, with everything inside, and gives it. It has no parent. Its scripts begin anew with the values from the editor
- `object:destroy()`: Removes the object and everything that belongs to it, after all scripts have run
- `object:drive(throttle, steer, [handbrake])`: Drives an object with CarPhysics until it is told otherwise. The throttle goes from -1, brake and back, to 1, and the steering from -1, left, to 1, right
- `object:emit(on)`: Starts or stops the object's ParticleEmitter
- `object:fade(opacity, [seconds])`: Changes the opacity of an interface element and everything inside over some time, or 0.3 seconds: `panel:fade(0)`
- `object:fly(throttle, pitch, roll, [yaw], [flaps], [brake])`: Flies an object with PlanePhysics until it is told otherwise. The throttle goes from 0 to 1, pitch from -1, nose down, to 1, nose up, and roll and yaw, the rudder, from -1, left, to 1, right. Flaps go from 0, in, to 1, out. Roll and yaw also steer on the ground, where the brake works
- `object:get(component)`: A copy of a component's settings as a table, or nil if it has no such component
- `object:get_geometry(name)`: A variable of the object's geometry nodes: its own value, or else that of the file. A curve is a list of vectors
- `object:get_off()`: Ends what `ride` started, beside the animal
- `object:get_shader(name)`: A value of the shader file that the object's material names
- `object:hear_action([action], [player])`: From now on the scripts of the object hear when players use an action, or any: `on_perform(action, value, player)` when it did what it is for, and `on_action(action, phase, value, player)` with the phases `"started"`, `"performed"` and `"canceled"`. Asking twice changes nothing. The component HearsActions does the same
- `object:ignore_action([action])`: The scripts of the object no longer hear an action, or any
- `object:keep()`: Keeps the object and everything inside when another scene is loaded
- `object:let_go([part])`: Ends what `reach` started, for one hand or foot or for all of them
- `object:look_at(place)`: Turns towards a place in the world
- `object:net_send(name, [value], [options])`: Sends a message to the same object on the other computers, whose scripts hear it as `on_net_message(name, value, player)`. The host reaches all others, and they reach only the host, which can check it and pass it on. Options: `to`, the number of a single player, and `quick`: it may get lost, but never holds up newer ones, for what is sent all the time
- `object:pause_walking(on)`: Stands still, or walks on to the same goal
- `object:play(animation, [options])`: Changes to an animation of the object or of what belongs to it. Does nothing if it is playing already. Options: `fade` in seconds, `speed`, `loop` and `restart`
- `object:play_over(animation, [options])`: Plays an animation on top of the current one, such as waving while walking. Options: `part` (only move this part of the model and what hangs on it), `fade`, `speed` and `loop`
- `object:play_toward(animation, x, y, [options])`: Changes to the pictures of an animation that look to where the object goes, for sprites made with 4 or 8 sides: `play_toward("run", 1, 0)` plays "run right". With 0, 0 it keeps looking to the same side. The name of a sprite without animations is "". Options: `speed`
- `object:push(impulse)`: Gives a body a single push. Heavier ones move less
- `object:reach(part, target, [options])`: Lets a hand or foot of a model with `Limbs` hold on to a place in the world or to an object, until `let_go`: `reach("Hand right", door)`. Options: `at` (where on the object, in its own space), `strength` (from 0 to 1) and `fade` (seconds until it is there)
- `object:remove(component)`: Takes a component away
- `object:ride(animal)`: Sits down on an object with `Mount`, such as a horse. The velocity that a script sets for the rider then moves the animal, until `get_off`
- `object:set(component, [changes])`: Changes some settings of a component, and adds it if it is missing: `object:set("PointLight", { intensity = 5 })`
- `object:set_force(force)`: Pushes a body all the time, until it is changed
- `object:set_geometry(name, [value])`: Changes a variable of the object's geometry nodes, only for this object: `object:set_geometry("height", 2)`. Takes a number, text, true or false, a vector, or for a curve a list of vectors. Without a value it is as in the file again. The model is built in the background and shows a moment later
- `object:set_shader(name, [value])`: Changes a value of the shader file that the object's material names, only for this object and everything inside it: `object:set_shader("fill", 0.5)`. Takes a number, a vector, a list of numbers, or for colors also `"#c2410c"`. Without a value it is as the material says again
- `object:set_variable(name, [value])`: Changes a variable of a script made of nodes on the object: `door:set_variable("is open", true)`
- `object:share(name, value)`: Keeps a value of an object the same for all players, such as its health, also for those who join later. The host and the player that the object belongs to can change it. `object:shared(name)` reads it
- `object:shared(name)`: The value that `object:share` keeps for all players, or nil
- `object:stop_over()`: Ends what `play_over` started
- `object:stop_walking()`: Ends what walk_to began, and what its NavAgent follows
- `object:teleport(place)`: Moves a body somewhere else without touching what is in between, and stops it
- `object:trigger(value)`: Sets off the rules in AnimationStates that wait for this trigger, for one frame
- `object:tune(options)`: Changes how the object's AudioSource sounds while it plays. `set` would start it from the beginning. Options: `volume`, `pitch`, `pan`, `paused`, and `restart`, which does start it from the beginning
- `object:turn(degrees)`: Turns by an angle around its own X, Y and Z
- `object:variable(name)`: What a variable of a script made of nodes on the object holds, or nil: `door:variable("is open")`. If several scripts have one of that name: `door:variable("lock.is open")`
- `object:walk_state()`: All about an object that walks, or nil without a NavAgent: a table with `walking`, `arrived`, `searching` while its way is worked out, `reachable`, `paused`, `crossing` while it is on a link, `goal`, the place it goes to, `left` in meters, `velocity`, and `points`, the corners that are still ahead
- `object:walk_to(target, [distance])`: Walks to a place or after an object, around walls and other figures, and stops `distance` meters before it. Then `on_arrive` is called. Uses the object's NavAgent, or gives it one
- `object:watch([target])`: Turns the head of a model with `Limbs` to a place in the world or to an object. Without a target, it looks ahead again

## In JavaScript and TypeScript

The same functions with their types. See [JavaScript](javascript.md). `Key` and the other short names stand for
names such as `"space"`, which code editors suggest.

```ts
find(name: string): Entity | null
findAll(name: string): Entity[]
findWith(component: string): Entity[]
platform(): "windows" | "macos" | "linux" | "android" | "ios" | "web"
quit(): void
restart(): void
spawn(what: string | ({ name?: string } & Record<string, unknown>), position?: Vector | null, rotation?: Vector | null): Entity
actions.controls(action: string, player?: number | null): { control: string; text: string; part?: string; schemes: string[]; changed: boolean }[]
actions.devices(player?: number | null): { id: number; kind: string; name: string }[]
actions.disable(map: string, player?: number | null): void
actions.enable(map: string, player?: number | null): void
actions.enableAction(action: string, on: boolean, player?: number | null): void
actions.held(action: string, player?: number | null): boolean
actions.isEnabled(map: string, player?: number | null): boolean
actions.isRebinding(): boolean
actions.lastValue(action: string, player?: number | null): number
actions.lastVector(action: string, player?: number | null): Vector
actions.leave(player: number): void
actions.list(map?: string | null): { name: string; map: string; path: string; about: string; kind: string }[]
actions.load(player?: number | null): void
actions.pair(player: number, device: number): void
actions.performed(action: string, player?: number | null): boolean
actions.players(): number[]
actions.pressed(action: string, player?: number | null): boolean
actions.prompt(action: string, player?: number | null): string
actions.rebind(action: string, options?: { part?: string; scheme?: string; player?: number; cancel?: string; seconds?: number; on_conflict?: string }): void
actions.rebound(): { action: string; result: string; control: string; text: string; conflicts: string[] } | null
actions.released(action: string, player?: number | null): boolean
actions.report(control: string, value: number | boolean | Vector): void
actions.reset(action?: string | null, player?: number | null): void
actions.save(player?: number | null): void
actions.scheme(player?: number | null): string | null
actions.schemes(): string[]
actions.sensitivity(action: string, player?: number | null): { amount: number; invert_x: boolean; invert_y: boolean }
actions.setControl(action: string, control: string, options?: { part?: string; scheme?: string; player?: number }): void
actions.setEnabled(on: boolean): void
actions.setScheme(scheme?: string | null, player?: number | null): void
actions.setSensitivity(action: string, amount?: number | null, options?: { invert_x?: boolean; invert_y?: boolean; player?: number }): void
actions.startJoining(most?: number): void
actions.stopJoining(): void
actions.stopRebinding(): void
actions.switchTo(map: string, player?: number | null): void
actions.value(action: string, player?: number | null): number
actions.vector(action: string, player?: number | null): Vector
audio.music(sound: string, options?: { volume?: number; fade?: number; loop?: boolean }): void
audio.play(sound: string, options?: { volume?: number; pitch?: number; variation?: number; pan?: number; position?: Vector }): void
audio.setVolume(group: "music" | "effects" | "voice" | "interface", volume: number): void
audio.stopMusic(fade?: number): void
camera.draw(name: string): void
camera.mouse(): Vector | null
camera.pixels(): Vector
camera.ray(pixels?: Vector): { origin: Vector; direction: Vector } | null
display.fullScreen(): boolean
display.setFullScreen(on: boolean): void
input.axis(negative: Key, positive: Key): number
input.cursor(): Vector
input.direction(): Vector
input.dragged(): Vector
input.fixMouseJumps(on: boolean): void
input.key(name: Key): boolean
input.keyPressed(name: Key): boolean
input.keyReleased(name: Key): boolean
input.lockMouse(locked: boolean): void
input.mouse(button: MouseButton): boolean
input.mouseLocked(): boolean
input.mouseMoved(): Vector
input.mousePressed(button: MouseButton): boolean
input.mouseReleased(button: MouseButton): boolean
input.pad(button: PadButton): boolean
input.padAxis(axis: PadAxis): number
input.padPressed(button: PadButton): boolean
input.scroll(): number
input.touch(): boolean
loading.isReady(name: string): boolean
loading.progress(name?: string): number
loading.start(name: string): void
material.get(material: string, name: string): number | Vector | number[] | null
material.set(material: string, name: string, value?: number | Vector | number[] | string | null): void
melt.blast(place: Vector, radius: number, power?: number | null, toss?: Vector | null): boolean
melt.gone(object: Entity): number
melt.heat(place: Vector, radius: number, heat: number, to?: Vector | null, share?: number): boolean
melt.isHot(object?: Entity | null): boolean
melt.ray(origin: Vector, direction: Vector, distance?: number | null): { object: Entity; point: Vector; normal: Vector; distance: number } | null
melt.reset(object?: Entity | null): void
melt.temperature(place: Vector): number
nav.nearest(place: Vector, distance?: number | null, options?: { agent?: Entity; radius?: number; height?: number; step?: number }): Vector | null
nav.path(from: Vector, to: Vector, options?: { agent?: Entity; radius?: number; height?: number; step?: number }): { points: Vector[]; length: number; complete: boolean } | null
nav.random(place: Vector, distance?: number | null, options?: { agent?: Entity; radius?: number; height?: number; step?: number }): Vector | null
nav.ray(from: Vector, to: Vector, options?: { agent?: Entity; radius?: number; height?: number; step?: number }): Vector | null
nav.ready(): boolean
net.address(): string
net.code(): string
net.host(options?: { name?: string; players?: number; lobby?: string; relay_only?: boolean }): void
net.isHost(): boolean
net.join(code?: string | null, options?: { name?: string; lobby?: string; relay_only?: boolean }): void
net.kick(player: number, reason?: string): void
net.leave(): void
net.player(): number
net.players(): { id: number; name: string; ping: number }[]
net.setOpen(open: boolean): void
net.simulate(delay: number, jitter?: number, loss?: number): void
net.state(): "off" | "connecting" | "hosting" | "joined"
particles.play(effect: string, place: Vector, options?: { scale?: number }): void
physics.at(place: Vector): Entity[]
physics.near(place: Vector, radius: number, ignore?: Entity | null): Entity[]
physics.overlap(what: number | Vector, place: Vector, options?: { rotation?: Vector; mask?: number; sensors?: boolean; ignore?: Entity }): Entity[]
physics.raycast(origin: Vector, direction: Vector, distance?: number | null, ignore?: Entity | null): { object: Entity; point: Vector; normal: Vector; distance: number } | null
physics.raycastAll(origin: Vector, direction: Vector, options?: { distance?: number; mask?: number; sensors?: boolean; ignore?: Entity }): { object: Entity; collider: Entity; point: Vector; normal: Vector; distance: number }[]
physics.setGravity(gravity: Vector): void
physics.sweep(what: number | Vector, place: Vector, direction: Vector, options?: { rotation?: Vector; distance?: number; mask?: number; sensors?: boolean; ignore?: Entity }): { object: Entity; collider: Entity; point: Vector; normal: Vector; distance: number } | null
quality.auto(on: boolean): void
quality.frameLimit(): number
quality.get(): "lowest" | "low" | "medium" | "high" | "ultra"
quality.graphics(): string
quality.graphicsChoices(): string[]
quality.isAuto(): boolean
quality.isResting(): boolean
quality.part(part: QualityPart): QualityDetail
quality.pausedFrameLimit(): number
quality.resolution(): number
quality.set(name: "lowest" | "low" | "medium" | "high" | "ultra"): void
quality.setFrameLimit(most: number): void
quality.setGraphics(name: string): void
quality.setPart(part: QualityPart, name: QualityDetail | "auto"): void
quality.setPausedFrameLimit(most: number): void
quality.setResolution(share: number): void
quality.setResting(on: boolean): void
quality.setWaitForDisplay(on: boolean): void
quality.textures(size: "auto" | "full" | "half" | "quarter"): void
quality.waitForDisplay(): boolean
quality.wantedGraphics(): string
save.read(name: string): any
save.write(name: string, value: unknown): void
scene.add(name: string, position?: Vector | null): Entity[]
scene.load(name: string): void
scene.name(): string
scene.names(): string[]
scene.restart(): void
sky.set(name: string): void
style.get(): "stylized" | "low poly" | "pixel art"
style.isAscii(): boolean
style.isFake3d(): boolean
style.set(name: "stylized" | "low poly" | "pixel art"): void
style.setAscii(on: boolean): void
style.setFake3d(on: boolean): void
terrain.add(place: Vector, radius: number, kind?: "auto" | "grass" | "sand" | "rock" | "earth" | "bare", rough?: number): number
terrain.changes(): string
terrain.depth(place: Vector): number | null
terrain.dig(place: Vector, radius: number, rough?: number): number
terrain.flatten(place: Vector, radius: number, seconds?: number): void
terrain.floor(place: Vector): number | null
terrain.isSolid(place: Vector): boolean
terrain.kind(place: Vector): "auto" | "grass" | "sand" | "rock" | "earth" | "bare" | null
terrain.paint(place: Vector, radius: number, kind: "auto" | "grass" | "sand" | "rock" | "earth" | "bare"): void
terrain.reset(): void
terrain.restore(changes: string): void
terrain.smooth(place: Vector, radius: number, seconds?: number): void
terrain.tunnel(from: Vector, to: Vector, radius: number, rough?: number): number
tiles.center(place: Vector): Vector | null
tiles.changes(): string
tiles.fill(from: Vector, to: Vector, tile: string | null, layer?: string): number
tiles.find(tile: string, layer?: string): Vector[]
tiles.get(place: Vector, layer?: string): string | null
tiles.isSolid(place: Vector): boolean
tiles.remove(place: Vector, radius?: number | null, layer?: string): number
tiles.reset(): void
tiles.restore(changes: string): void
tiles.set(place: Vector, tile: string | null, layer?: string): boolean
tiles.size(): Vector | null
time.delta(): number
time.now(): number
time.setSpeed(speed: number): void
ui.focus(object?: Entity | null): void
ui.hovered(): boolean
ui.size(): Vector
ui.theme(name?: string | null, changes?: Record<string, unknown>): void
water.height(place: Vector): number | null

object.active: boolean
object.airSpeed: number // read only
object.animation: string | null // read only
object.animations: string[] // read only
object.arrived: boolean // read only
object.bank: number // read only
object.carSpeed: number // read only
object.children: Entity[] // read only
object.choice: number
object.climb: number // read only
object.climbing: boolean // read only
object.enabled: boolean
object.focused: boolean // read only
object.forward: Vector // read only
object.grounded: boolean // read only
object.held: boolean // read only
object.heldAt: Vector | null // read only
object.heldOver: Entity | null // read only
object.hovered: boolean // read only
object.icon: string
object.isMine: boolean // read only
object.mass: number | null // read only
object.name: string
object.on: boolean
object.opacity: number
object.parent: Entity | null
object.picture: number
object.player: number
object.playing: boolean // read only
object.position: Vector
object.riding: Entity | null // read only
object.right: Vector // read only
object.rotation: Vector
object.scale: Vector
object.scroll: number
object.sliding: number // read only
object.spin: Vector
object.stalled: number // read only
object.swimming: boolean // read only
object.text: string
object.up: Vector // read only
object.value: number
object.velocity: Vector
object.visible: boolean
object.walking: boolean // read only
object.wayLeft: number // read only
object.worldPosition: Vector
object.writing: boolean

object.animate(value: string, number: number | boolean): void
object.copy(position?: Vector, rotation?: Vector): Entity
object.destroy(): void
object.drive(throttle: number, steer: number, handbrake?: boolean): void
object.emit(on: boolean): void
object.fade(opacity: number, seconds?: number): void
object.fly(throttle: number, pitch: number, roll: number, yaw?: number, flaps?: number, brake?: boolean): void
object.get(component: string): any
object.getGeometry(name: string): any
object.getOff(): void
object.getShader(name: string): number | Vector | number[] | null
object.hearAction(action?: string | null, player?: number | null): void
object.ignoreAction(action?: string | null): void
object.keep(): void
object.letGo(part?: string): void
object.lookAt(place: Vector): void
object.netSend(name: string, value?: any, options?: { to?: number; quick?: boolean }): void
object.pauseWalking(on: boolean): void
object.play(animation: string, options?: { fade?: number; speed?: number; loop?: boolean; restart?: boolean }): void
object.playOver(animation: string, options?: { part?: string; fade?: number; speed?: number; loop?: boolean }): void
object.playToward(animation: string, x: number, y: number, options?: { speed?: number }): void
object.push(impulse: Vector): void
object.reach(part: string, target: Vector | Entity, options?: { at?: Vector; strength?: number; fade?: number }): void
object.remove(component: string): void
object.ride(animal: Entity): void
object.set(component: string, changes?: Record<string, unknown>): void
object.setForce(force: Vector): void
object.setGeometry(name: string, value?: number | string | boolean | Vector | Vector[] | null): void
object.setShader(name: string, value?: number | Vector | number[] | string | null): void
object.setVariable(name: string, value?: any): void
object.share(name: string, value: any): void
object.shared(name: string): any
object.stopOver(): void
object.stopWalking(): void
object.teleport(place: Vector): void
object.trigger(value: string): void
object.tune(options: { volume?: number; pitch?: number; pan?: number; paused?: boolean; restart?: boolean }): void
object.turn(degrees: Vector): void
object.variable(name: string): any
object.walkState(): { walking: boolean; arrived: boolean; searching: boolean; reachable: boolean; paused: boolean; crossing: boolean; goal: Vector | null; left: number; velocity: Vector; points: Vector[] } | null
object.walkTo(target: Vector | Entity, distance?: number): void
object.watch(target?: Vector | Entity | null): void
```
