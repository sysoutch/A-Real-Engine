using System;
using System.Collections.Generic;
using System.Linq;
using RealEngine;
using static RealEngine.Engine;

/// <summary>
/// The inventory of the player: a window with slots, and a quick bar at the bottom of the screen. What items there are is
/// in items.prefab.ron. Bag.cs keeps what is in the slots.
///
/// Other scripts can use it, slots are counted from 1 and the quick bar has the first ones:
///   var bag = Find("Inventory").Script&lt;Inventory&gt;();
///   bag.Add("Bread", 2)      gives how many had no room
///   bag.Remove("Key", 1)     gives whether there were enough
///   bag.Count("Coin"), bag.Use(slot), bag.Drop(slot, count), bag.Move(from, to), bag.Split(slot),
///   bag.Open(), bag.Close(), bag.Save(), bag.Load() and bag.Clear()
/// In another language, send the same: find("Inventory"):send("add", "Bread", 2).
///
/// The scripts of the player can have these functions:
///   OnInventory(string item, int count)   there are now so many of an item
///   OnHoldItem(string item)               the chosen slot of the quick bar has this now, or "" for nothing
///   and what the items name in `does`, such as Heal(float amount, string item)
/// </summary>
public class Inventory : Script
{
    public string Who = "Player"; // whose it is
    public int Slots = 24; // with those of the quick bar
    public int Quick = 6; // slots in the quick bar, at most 9
    public string Items = "library/inventory/items.prefab.ron"; // what there is
    public string Key = "i"; // opens and closes the window
    public string PadOpen = "right stick"; // the same on a gamepad: press the stick
    public string PadUse = "b"; // uses what is chosen in the quick bar. The shoulder buttons choose
    public string SaveAs = ""; // a name, such as inventory, keeps everything for the next time
    public float Volume = 0.6f; // of its sounds

    const string Home = "library/inventory/";

    /// <summary>What an item is if its object does not say so. The same as in item.lua.</summary>
    sealed class Kind
    {
        public string About = "", Icon = "package", Does = "", Pickup = Home + "pickup.prefab.ron";
        public Vector Color = new(0.3f, 0.3f, 0.3f);
        public int Most = 10;
        public float Amount = 1;
        public bool UsedUp = true;
    }

    /// <summary>What the player took of something that lies in the scene.</summary>
    sealed class Rest
    {
        public string Id;
        public int Count;
    }

    /// <summary>What the player dropped.</summary>
    sealed class Lying
    {
        public string Id, Scene, Item;
        public int Count;
        public Vector Place;
    }

    // In the window, for the slot under the mouse or the one that keys chose.
    static readonly (string Key, string Pad) UseWith = ("f", "y"), SplitWith = ("x", "x"), DropWith = ("q", "right trigger");

    // Sizes, in units of the interface. The slots are those of slot.prefab.ron.
    const int SlotSize = 72, Gap = 10, Edge = 10, Columns = 6;
    const int MostRows = 3; // the others are reached by scrolling
    const int Head = 64, Space = 24;
    static readonly Vector Padding = new(28, 24), DetailSize = new(280, 452);
    const int Line = 27; // a line of text with the gap around it
    const int SmallSize = 60; // a slot of the quick bar on the screen
    const int AboveFingers = 260; // on a phone held upright, the buttons for fingers are below
    const float DropAhead = 1.2f, DropDepth = 4, NoteSeconds = 1.6f;

    Bag bag;
    readonly Dictionary<string, Kind> known = new();
    readonly Dictionary<string, int> told = new(); // how many of each item the player heard of last
    readonly List<Rest> left = new();
    readonly List<Lying> lying = new();
    int nextId = 1, quickNow = 1;
    string held = "";

    readonly Dictionary<string, Entity> parts = new();
    readonly List<Entity> cells = new(), small = new();
    readonly Dictionary<Entity, int> number = new();
    readonly Dictionary<Entity, string> shown = new();
    HashSet<int> over = new();
    int chosen, pointed, pulled; // slots, or 0
    bool wasOpen, dirty, unsaved, fingers;
    Timer fading;
    Vector size;

    // -------------------------------------------------------------------- start

    public override void Start() => Prepare();

    /// <summary>Others may ask before this script has started.</summary>
    void Prepare()
    {
        if (bag != null) return;
        Quick = Math.Max(0, Math.Min(Math.Min(9, Quick), Slots));
        ReadItems();
        bag = new Bag(Slots, item => item != null && known.TryGetValue(item, out var kind) ? kind.Most : 0);
        Build();
        Load();
    }

    /// <summary>Each object of the prefab is an item, with its fields below Scripts.</summary>
    void ReadItems()
    {
        var shelf = Spawn(Items);
        foreach (var thing in shelf.Children)
        {
            var kind = new Kind();
            var scripts = thing.GetComponent("Scripts");
            for (var index = 0; index < scripts.Count; index++)
            {
                var values = scripts[index]["values"];
                if (values.Count == 0) continue;
                Data Of(string field) => values[field] is { IsNil: false } one ? one["value"] : default;
                kind.About = Of("about").Text ?? kind.About;
                kind.Icon = Of("icon").Text ?? kind.Icon;
                kind.Does = Of("does").Text ?? kind.Does;
                kind.Pickup = Of("pickup").Text ?? kind.Pickup;
                if (Of("color") is { IsNil: false } color) kind.Color = color.Vector;
                if (Of("most") is { IsNil: false } most) kind.Most = Math.Max(1, (int)most.Number);
                if (Of("amount") is { IsNil: false } amount) kind.Amount = amount.Number;
                if (Of("used_up") is { IsNil: false } usedUp) kind.UsedUp = usedUp.Bool;
            }
            known[thing.Name] = kind;
        }
        shelf.Destroy();
    }

    /// <summary>The part with this name, somewhere inside.</summary>
    static Entity Part(Entity thing, string name)
    {
        foreach (var child in thing.Children)
            if ((child.Name == name ? child : Part(child, name)) is { } found)
                return found;
        return null;
    }

    void Build()
    {
        var screen = Spawn(Home + "screen.prefab.ron");
        screen.Parent = Entity; // goes when the inventory goes
        foreach (var name in new[]
                 {
                     "Window", "Bar", "Bar slots", "Note", "Pulled", "Slots", "Quick title", "Quick slots", "Help", "Content",
                     "Left", "Details", "Item picture", "Item name", "About", "Use", "Split", "Drop",
                 })
            parts[name] = Part(screen, name);
        for (var slot = 1; slot <= Slots; slot++)
            cells.Add(Cell(slot, parts[slot <= Quick ? "Quick slots" : "Slots"]));
        for (var slot = 1; slot <= Quick; slot++)
        {
            var cell = Cell(slot, parts["Bar slots"]);
            cell.SetComponent("UiElement", new { size = new Vector(SmallSize, SmallSize) });
            // Keys and gamepads control the game while the window is closed.
            cell.SetComponent("UiButton", new { keyboard = false });
            small.Add(cell);
        }
        Part(Part(screen, "Open"), "Key").Text = Key.ToUpperInvariant();
        parts["Quick title"].Visible = parts["Quick slots"].Visible = Quick > 0;
        parts["Slots"].Visible = Slots > Quick;
    }

    Entity Cell(int slot, Entity parent)
    {
        var cell = Spawn(Home + "slot.prefab.ron");
        cell.Parent = parent;
        number[cell] = slot;
        Part(cell, "Key").Text = slot <= Quick ? $"{slot}" : "";
        return cell;
    }

    // -------------------------------------------------------- for other scripts

    public int Add(string item, int count = 1)
    {
        Prepare();
        if (!known.ContainsKey(item))
        {
            Print($"There is no item `{item}` in {Items}");
            return count;
        }
        var rest = bag.Add(item, count);
        if (rest < count) Changed();
        return rest;
    }

    public bool Remove(string item, int count = 1)
    {
        Prepare();
        var done = bag.Remove(item, count);
        if (done) Changed();
        return done;
    }

    public int Count(string item)
    {
        Prepare();
        return bag.Count(item);
    }

    public bool Move(int from, int to)
    {
        Prepare();
        var done = bag.Move(from, to);
        if (done) Changed();
        return done;
    }

    /// <summary>Puts half of a stack into an empty slot. Gives that slot, or 0.</summary>
    public int Split(int slot)
    {
        Prepare();
        var to = bag.Split(slot);
        if (to > 0) Changed();
        else if (bag.At(slot) is { Count: > 1 }) Say("There is no empty slot");
        return to;
    }

    /// <summary>Calls what the item does in the scripts of the player. Gives whether it does anything.</summary>
    public bool Use(int slot)
    {
        Prepare();
        var (name, player) = (bag.At(slot)?.Item, Find(Who));
        if (name == null || player == null || known[name].Does == "") return false;
        var item = known[name];
        if (item.UsedUp) bag.Take(slot, 1);
        Changed();
        Sound("use");
        player.Send(item.Does, item.Amount, name);
        return true;
    }

    /// <summary>Puts things on the ground in front of the player: so many of a slot, or all of it.</summary>
    public bool Drop(int slot, int count = int.MaxValue)
    {
        Prepare();
        var (item, player) = (bag.At(slot)?.Item, Find(Who));
        if (item == null || player == null) return false;
        var dropped = bag.Take(slot, count);
        if (dropped == 0) return false;
        var one = new Lying { Id = $"dropped {nextId++}", Scene = Scene.Name(), Item = item, Count = dropped, Place = Ground(player) };
        lying.Add(one);
        Lay(one);
        Changed();
        Sound("drop");
        return true;
    }

    public bool IsOpen => parts["Window"].Visible;

    public void Open()
    {
        Prepare();
        if (IsOpen) return;
        parts["Window"].Visible = true;
        chosen = pulled = 0;
        dirty = true;
    }

    public void Close()
    {
        Prepare();
        if (!IsOpen) return;
        parts["Window"].Visible = false;
        Closed();
    }

    public void Toggle()
    {
        Prepare();
        if (IsOpen) Close();
        else Open();
    }

    /// <summary>Forgets everything, also what was saved, for a new game.</summary>
    public void Clear()
    {
        Prepare();
        bag.Clear();
        left.Clear();
        lying.Clear();
        Changed();
    }

    public void Save()
    {
        Prepare();
        if (SaveAs != "")
            RealEngine.Save.Write(SaveAs, Data.Of(new
            {
                slots = bag.Pack(),
                left = left.Select(one => new { id = one.Id, count = one.Count }),
                lying = lying.Select(one => new { id = one.Id, scene = one.Scene, item = one.Item, count = one.Count, place = one.Place }),
                next_id = nextId,
            }));
        unsaved = false;
    }

    /// <summary>Back to what was saved last, if anything was.</summary>
    public void Load()
    {
        Prepare();
        var saved = SaveAs != "" ? RealEngine.Save.Read(SaveAs) : default;
        if (!saved.IsNil)
        {
            bag.Unpack(saved["slots"]);
            left.Clear();
            lying.Clear();
            nextId = (int)saved["next_id"].Number;
            for (var index = 0; index < saved["left"].Count; index++)
            {
                var one = saved["left"][index];
                left.Add(new Rest { Id = one["id"].Text, Count = (int)one["count"].Number });
            }
            for (var index = 0; index < saved["lying"].Count; index++)
            {
                var one = saved["lying"][index];
                lying.Add(new Lying
                {
                    Id = one["id"].Text, Scene = one["scene"].Text, Item = one["item"].Text, Count = (int)one["count"].Number,
                    Place = one["place"].Vector,
                });
            }
            foreach (var one in lying.Where(one => one.Scene == Scene.Name() && Find(one.Id) == null)) Lay(one);
        }
        Changed();
        unsaved = false;
    }

    // --------------------------------------------------- what lies on the ground

    /// <summary>A pickup came into the scene. Tells it what the player took of it in a saved game.</summary>
    public void Found(Entity pickup, string id)
    {
        Prepare();
        if (left.Find(one => one.Id == id) is { } known) pickup.Send("keep", known.Count);
    }

    /// <summary>The player stands at a pickup.</summary>
    public void Offer(Entity pickup, string id, string item, int count)
    {
        var rest = Add(item, count);
        if (rest < count)
        {
            Say($"+{count - rest}  {item}");
            Sound("taken");
            Remember(id, rest);
        }
        else
        {
            Say("The inventory is full");
        }
        pickup.Send("keep", rest);
    }

    void Remember(string id, int rest)
    {
        if (lying.Find(one => one.Id == id) is { } dropped)
        {
            dropped.Count = rest;
            if (rest == 0) lying.Remove(dropped);
        }
        else if (left.Find(one => one.Id == id) is { } placed) placed.Count = rest;
        else left.Add(new Rest { Id = id, Count = rest });
        unsaved = true;
    }

    void Lay(Lying one)
    {
        if (!known.TryGetValue(one.Item, out var item)) return; // the game no longer has it
        var pickup = Spawn(IsFlat ? new Kind().Pickup : item.Pickup, one.Place);
        pickup.Name = one.Id;
        pickup.Send("dropped", one.Id, one.Item, one.Count);
    }

    bool IsFlat => Find(Who) is { } player && player.GetComponent("Dimension") is { IsNil: false } flat && flat.Text == "D2";

    /// <summary>Where something lands that the player drops.</summary>
    Vector Ground(Entity player)
    {
        var at = player.WorldPosition;
        if (IsFlat) return at;
        var ahead = new Vector(player.Forward.X, 0, player.Forward.Z).Normalized;
        if (Physics.Raycast(at, ahead, DropAhead, player) == null) at += ahead * DropAhead;
        return Physics.Raycast(at, new Vector(0, -1, 0), DropDepth, player)?.Point ?? at;
    }

    /// <summary>A pickup in 2D asks for the icon of its item.</summary>
    public void NameSign(Entity sign, string item)
    {
        Prepare();
        Draw(sign, known.TryGetValue(item, out var kind) ? kind : new Kind());
    }

    // ------------------------------------------------------------- every picture

    public override void Update(float dt)
    {
        Fit();
        var isOpen = IsOpen;
        if (wasOpen && !isOpen) Closed(); // with Escape, B or the button in the corner
        wasOpen = isOpen;
        if (Input.KeyPressed(Key) || Input.PadPressed(PadOpen))
        {
            if (isOpen || dt > 0) Toggle();
        }
        else if (isOpen) UseWindow();
        else if (dt > 0) UseBar(); // not behind a pause menu
        if (dirty)
        {
            dirty = false;
            Show();
        }
        if (unsaved) Save();
    }

    void Closed()
    {
        wasOpen = false;
        chosen = pulled = 0;
        parts["Pulled"].Visible = false;
        dirty = true;
    }

    void UseBar()
    {
        for (var slot = 1; slot <= Quick; slot++)
            if (Input.KeyPressed($"{slot}"))
                Pick(slot);
        if (Quick == 0) return;
        var step = (Input.PadPressed("right bumper") ? 1 : 0) - (Input.PadPressed("left bumper") ? 1 : 0);
        if (step != 0)
        {
            quickNow = (quickNow - 1 + step + Quick) % Quick + 1;
            dirty = true;
        }
        if (Input.PadPressed(PadUse)) Use(quickNow);
    }

    /// <summary>Chooses a slot of the quick bar, and uses what is in it.</summary>
    void Pick(int slot)
    {
        quickNow = slot;
        dirty = true;
        Use(slot);
    }

    /// <summary>
    /// The slot under the mouse, or the one that keys or a gamepad chose. If a mouse lies still on another one, the one
    /// that came last counts.
    /// </summary>
    int Under()
    {
        var (now, under) = (new HashSet<int>(), 0);
        for (var slot = 1; slot <= Slots; slot++)
        {
            if (!cells[slot - 1].Hovered) continue;
            now.Add(slot);
            if (under == 0 || !over.Contains(slot) || slot == pointed && over.Contains(under)) under = slot;
        }
        over = now;
        return under;
    }

    static bool Asked((string Key, string Pad) what) => Input.KeyPressed(what.Key) || Input.PadPressed(what.Pad);

    void UseWindow()
    {
        var under = Under();
        Pull(under);
        if (under != pointed)
        {
            pointed = under;
            dirty = true;
        }
        if (under == 0) return;
        if (Asked(UseWith)) Use(under);
        else if (Asked(SplitWith) || Input.MousePressed("right")) Split(under);
        else if (Asked(DropWith)) Drop(under);
        for (var slot = 1; slot <= Quick; slot++)
            if (Input.KeyPressed($"{slot}"))
                Move(under, slot);
    }

    /// <summary>A stack goes along with the mouse while its button is held, and into the slot where it is let go.</summary>
    void Pull(int under)
    {
        var picture = parts["Pulled"];
        if (pulled > 0 && !cells[pulled - 1].Held)
        {
            var from = pulled;
            pulled = 0;
            picture.Visible = false;
            if (under > 0 && under != from)
            {
                chosen = 0;
                Move(from, under);
            }
        }
        if (pulled == 0 && bag.At(under) is { } stack && cells[under - 1].Held)
        {
            pulled = under;
            Draw(picture, known[stack.Item]);
        }
        if (pulled > 0)
        {
            var position = Input.Cursor() * (Ui.Size().X / Math.Max(1, Camera.Pixels().X));
            picture.SetComponent("UiElement", new { position, visible = under != pulled && !Input.Touch() });
        }
    }

    public override void OnClick(Entity button)
    {
        if (button.Name == "Open") Open();
        else if (button == parts["Use"]) Use(chosen);
        else if (button == parts["Split"]) Split(chosen);
        else if (button == parts["Drop"]) Drop(chosen);
        else if (number.TryGetValue(button, out var slot))
        {
            if (small.Contains(button)) Pick(slot);
            else Choose(slot);
        }
    }

    /// <summary>The first slot is what to move, and the second one where to.</summary>
    void Choose(int slot)
    {
        if (chosen > 0)
        {
            var from = chosen;
            chosen = 0;
            Move(from, slot);
        }
        else if (bag.At(slot) != null) chosen = slot;
        dirty = true;
    }

    // --------------------------------------------------------------- how it looks

    /// <summary>After every change: shows it, tells the player, and saves it.</summary>
    void Changed()
    {
        dirty = unsaved = true;
        if (bag.At(chosen) == null) chosen = 0;
        var player = Find(Who);
        if (player == null) return;
        foreach (var item in known.Keys)
        {
            var count = bag.Count(item);
            if (count == told.GetValueOrDefault(item)) continue;
            told[item] = count;
            player.Send("OnInventory", item, count);
        }
    }

    static void Draw(Entity thing, Kind item)
    {
        if (item == null) thing.SetComponent("UiIcon", new { name = "" });
        else thing.SetComponent("UiIcon", new { name = item.Icon, color = item.Color });
    }

    void ShowCell(Entity cell, Stack stack, bool on)
    {
        var looks = stack == null ? "" : $"{stack.Item} {stack.Count}";
        cell.On = on;
        if (shown.GetValueOrDefault(cell) == looks) return;
        shown[cell] = looks;
        Draw(Part(cell, "Picture"), stack == null ? null : known[stack.Item]);
        Part(cell, "Count").Text = stack is { Count: > 1 } ? $"{stack.Count}" : "";
    }

    void Show()
    {
        for (var slot = 1; slot <= Slots; slot++) ShowCell(cells[slot - 1], bag.At(slot), slot == chosen);
        for (var slot = 1; slot <= Quick; slot++) ShowCell(small[slot - 1], bag.At(slot), slot == quickNow);
        parts["Bar"].Visible = !IsOpen;
        ShowDetails();

        var (now, player) = (Quick > 0 ? bag.At(quickNow)?.Item ?? "" : "", Find(Who));
        if (now == held || player == null) return;
        held = now;
        player.Send("OnHoldItem", held);
    }

    /// <summary>What was chosen, or else what the mouse is on.</summary>
    void ShowDetails()
    {
        var one = bag.At(chosen);
        var stack = one ?? bag.At(pointed);
        var item = stack == null ? null : known[stack.Item];
        Draw(parts["Item picture"], item);
        parts["Item name"].Text = stack?.Item ?? "Nothing chosen";
        parts["About"].Text = item?.About ?? "Choose a stack to see what it is, and then the slot where you want it.";
        parts["Use"].Enabled = one != null && item.Does != "";
        parts["Split"].Enabled = one is { Count: > 1 };
        parts["Drop"].Enabled = one != null;

        var keys = $"{UseWith.Key.ToUpperInvariant()}  Use      {SplitWith.Key.ToUpperInvariant()}  Split      {DropWith.Key.ToUpperInvariant()}  Drop";
        if (Quick > 0) keys += $"      1 to {Quick}  Quick bar";
        parts["Help"].Text = Input.Touch() ? ""
            : Actions.Scheme() == "Gamepad" ? "Y  Use      X  Split      RT  Drop      B  Close"
            : keys;
    }

    /// <summary>A short line above the quick bar.</summary>
    void Say(string text)
    {
        var note = parts["Note"];
        note.Text = text;
        note.Visible = true;
        fading?.Cancel();
        fading = After(NoteSeconds, () => note.Visible = false);
    }

    void Sound(string name) => Audio.Play($"{Home}{name}.wav", volume: Volume, variation: 0.05f);

    static int High(int rows) => rows > 0 ? rows * SlotSize + (rows - 1) * Gap + 2 * Edge : 0;
    static int Rows(int slots) => (slots + Columns - 1) / Columns;

    /// <summary>Wide screens have what was chosen beside the slots, and high ones below them.</summary>
    void Fit()
    {
        var (now, touch) = (Ui.Size(), Input.Touch());
        if (now == size && touch == fingers) return;
        (size, fingers, dirty) = (now, touch, true);
        var grid = High(Math.Min(MostRows, Rows(Slots - Quick)));
        var quick = High(Rows(Quick));
        var side = new Vector(Columns * SlotSize + (Columns - 1) * Gap + 2 * Edge, grid + (quick > 0 ? quick + Line : 0) + Line + 3 * Gap);
        var isWide = size.X >= side.X + Space + DetailSize.X + 2 * Padding.X + 2 * Edge;
        var content = isWide
            ? new Vector(side.X + Space + DetailSize.X, Math.Max(side.Y, DetailSize.Y))
            : new Vector(side.X, side.Y + Space + DetailSize.Y);
        var tall = Math.Min(content.Y + Head + 2 * Padding.Y, size.Y - 2 * Edge);

        void Size(string part, float width, float height) =>
            parts[part].SetComponent("UiElement", new { size = new Vector(width, height) });
        Size("Window", content.X + 2 * Padding.X, tall);
        parts["Content"].SetComponent("UiList", new { direction = isWide ? "Right" : "Down" });
        Size("Left", side.X, side.Y);
        Size("Slots", side.X, grid);
        Size("Quick slots", side.X, quick);
        Size("Details", isWide ? DetailSize.X : side.X, DetailSize.Y);
        var up = fingers && size.Y > size.X ? AboveFingers : 16;
        parts["Bar"].SetComponent("UiElement", new { position = new Vector(0, -up) });
        parts["Note"].SetComponent("UiElement", new { position = new Vector(0, -up - SmallSize - 20) });
    }
}
