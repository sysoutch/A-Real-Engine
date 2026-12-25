# Figures that find their way

Enemies, helpers and whole crowds walk around walls, up ramps and stairs, over
bridges and through open doors, and make room for each other. You say where to, and
nothing has to be prepared: the engine works out by itself where they can walk, and
again where something changes.

[![Two crowds change places through a yard with walls, a door and a bridge](../website/clips/docs/crowd.webp "A hundred figures change places. The red door opens and closes.")](../website/clips/docs/crowd.mp4)

## A follower in one minute

1. Choose **Create > Walking > Walking figure**, or select an object of your own and
   add the component **NavAgent**.
2. Write the name of an object into **Follow**, such as `Player`.
3. Press Play. The figure comes after it, whatever is in between.

A new project of the type **Adventure** has a slime that does this. It sleeps behind
a wall until the player is near. Its script is `scripts/slime.lua`.

## See where they can walk

Press the button with the walker at the top right of the scene view. Everything blue is
ground that figures can stand on, and the lines are where it ends.

![The scene view with blue ground on two floors, a ramp, a ladder and a jump](../website/img/docs/walkable.webp "Blue ground on two floors. Pink are a ladder and a jump over the gap.")

The layer keeps a distance to walls, because the middle of a figure cannot get closer.
It is worked out for the selected NavAgent, or for the first one in the scene: a wide
figure does not fit through a narrow door. While the game runs, yellow lines show the way that
each figure takes. A red one ends where it cannot get any further.

Blue ground is wherever something solid is: a **Collider**, a **MeshCollider** or
[ground to dig in](terrain.md).

## The settings of a NavAgent

- **Speed** and **Acceleration**: how fast it walks, and how quickly it gets there.
- **Turning**: how quickly it turns to where it walks. 0 leaves its rotation alone.
- **Stop distance**: how far before the goal it stops.
- **Follow**: the name of an object that it walks after. Leave it empty if a script says where to.
- **Avoid**: whether it steps aside for others.
- **Radius** and **Height**: how much room it needs.
- **Step** and **Slope**: the highest step and the steepest slope that it walks up.

With a **CharacterController** it falls, stands on things and pushes them. A **RigidBody**
works too, and in 2D it needs a **Gravity scale** of 0. Without either it is
moved along the ground.

Give figures that are alike the same radius, height, step and slope. For every other
size the engine works out ground of its own.

## In scripts

```lua
local Guard = { sight = 8 }

function Guard:start()
    self.home = self.entity.position
end

function Guard:update()
    local player = find("Player")
    local near = player.position:distance(self.entity.position) < self.sight
    if near and not self.hunting then
        self.entity:walk_to(player)
    elseif self.hunting and not near then
        self.entity:walk_to(self.home)
    end
    self.hunting = near
end

function Guard:on_arrive()
    print("I am there")
end

return Guard
```

`walk_to` takes an object or a place. An object is followed, and `on_arrive()` is called whenever
the figure has caught up with it. It works on any object: one without a NavAgent gets
one. A second value is how far before the goal to stop.

| On an object | What it does |
| --- | --- |
| `walk_to(target, distance)` | Walks to a place, or after an object |
| `stop_walking()` | Forgets the goal |
| `pause_walking(on)` | Stands still, and later goes on to the same goal |
| `walking`, `arrived`, `way_left` | Whether it is on its way, whether it is there, and how many meters are left |
| `walk_state()` | All of that at once, and whether the goal can be reached |

These ask about the ground, without anybody walking:

| Function | What it gives |
| --- | --- |
| `nav.path(from, to)` | The `points`, the `length` and whether it is `complete`. If it is not, it ends as close as one gets |
| `nav.nearest(place, distance)` | The closest place to stand, for example to put a new enemy there |
| `nav.random(place, distance)` | Some place that can be reached from there, for figures that wander about |
| `nav.ray(from, to)` | Where a wall or an edge is on the straight line, or nothing if the way is free |

They count for a figure of the size of the scene's first NavAgent. For another one, add
`{ agent = object }`.

In C# they are `Entity.WalkTo`, `OnArrive` and `Nav.Path`, and in JavaScript
`entity.walkTo`, `onArrive` and `nav.path`. All of them are in the
[script functions](script-api.md). Scripts from Unity with a `NavMeshAgent`
[work as they are](unity.md).

## Doors, crates and dug tunnels

Whatever stands still for a moment is a wall, and ways lead around it. When a door
opens, a crate is pushed aside, a player digs a tunnel or rock melts away, only the ground
around it is worked out again. That happens in the background, so the game does not
stutter, and figures on their way look for a better one.

While something moves, figures step aside for it. The component **NavObstacle**
changes how an object is in the way:

- **Wall**: ways lead around it when it stands still, as without the component.
- **Avoid**: ways lead through it, and figures step aside. For what moves all the time.
- **Nothing**: figures walk as if it was not there, for curtains and things that give way.

With a **Size** it needs no Collider. **Create > Walking > No-go area** is such a box: it keeps
figures out, but not the player.

## Jumps and ladders

Where there is no ground between, a **NavLink** leads across. Choose **Create >
Walking > Jump** or **Ladder**, and put it on the ground where it begins. **To** is where it
ends, seen from there. Both ends must be on blue ground.

- **Kind**: `Jump` goes in an arc, `Climb` straight up, `Walk` straight ahead.
- **Both ways**: turn it off for ledges that one only jumps down from.
- **Height**: how high a jump goes above its higher end.
- **Cost**: how many meters longer it counts. With a large number, figures only take
  it if everything else is a long way round.

The link brings no picture. Put your own ladder there. While a figure is on a link,
`walk_state().crossing` is true, for its animation.

## In 2D

Games that are seen from above work in the same way: ways lead around everything that has a
**Collider** and the **Dimension** D2. Set **Turning** to 0 if the picture should not turn.

Games seen from the side, such as a jump and run, have no ground in this sense. Let
their enemies walk to and fro between two places, or fly straight.

## In Rust

The crate is `real_nav`:

```rust
fn hunt(mut hunters: Query<&mut NavState>, player: Single<Entity, With<Player>>) {
    for mut hunter in &mut hunters {
        hunter.walk_to(Goal::Object(*player));
    }
}
```

`Nav` answers questions about ways: `nav.way(&figure, from, to)`. The yard above is an
example, and `--measure` says how long it takes on your computer:

```
cargo run -p real_demos --example walkers
```

## Good to know

- Figures cannot walk onto a platform that is moving. Once it stands still, they can.
- They walk everywhere at the same cost. There are no kinds of ground that they would rather
  avoid, apart from NavObstacle.
- Trunks of a **Plant** are solid while the game runs. The layer shows them only then.
- A hundred figures at once are no trouble. In a crowd, a **RigidBody** of the kind Kinematic costs about a third of a
  **CharacterController**, and no body at all even less.
- At a goal that is taken, the others stand around it.
- When a figure does not come: turn on the layer. If its goal is not on blue ground, the way
  ends as close as it gets, and `walk_state().reachable` is false.
