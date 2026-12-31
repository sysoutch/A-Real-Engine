using System;
using System.Collections.Generic;
using System.Linq;
using RealEngine;

/// <summary>So many of an item, in one slot.</summary>
public sealed class Stack
{
    public string Item;
    public int Count;
}

/// <summary>What is in the slots of an inventory, and nothing about how it looks. Slots are counted from 1.</summary>
public sealed class Bag
{
    readonly Func<string, int> most;
    readonly Stack[] stacks;

    /// <summary><paramref name="most"/> says how many of an item fit into one slot.</summary>
    public Bag(int size, Func<string, int> most)
    {
        stacks = new Stack[size];
        this.most = most;
    }

    public int Size => stacks.Length;

    /// <summary>The stack in a slot, or null.</summary>
    public Stack At(int slot) => slot >= 1 && slot <= Size ? stacks[slot - 1] : null;

    public int Count(string item) => stacks.Where(stack => stack?.Item == item).Sum(stack => stack.Count);

    public void Clear() => Array.Clear(stacks);

    /// <summary>Puts things in: first onto stacks of the same item, then into empty slots. Gives how many had no room.</summary>
    public int Add(string item, int count)
    {
        var fits = most(item);
        foreach (var stack in stacks.Where(stack => stack?.Item == item))
        {
            var step = Math.Clamp(fits - stack.Count, 0, Math.Max(0, count));
            stack.Count += step;
            count -= step;
        }
        for (var index = 0; index < Size && count > 0 && fits > 0; index++)
        {
            if (stacks[index] != null) continue;
            stacks[index] = new Stack { Item = item, Count = Math.Min(count, fits) };
            count -= stacks[index].Count;
        }
        return count;
    }

    /// <summary>Takes things out of a slot. Gives how many there were.</summary>
    public int Take(int slot, int count)
    {
        var stack = At(slot);
        if (stack == null) return 0;
        var step = Math.Clamp(count, 0, stack.Count);
        stack.Count -= step;
        if (stack.Count == 0) stacks[slot - 1] = null;
        return step;
    }

    /// <summary>Takes things out wherever they are, the last slots first. All of them or, if there are not enough, none.</summary>
    public bool Remove(string item, int count)
    {
        if (count < 0 || Count(item) < count) return false;
        for (var slot = Size; slot >= 1; slot--)
            if (At(slot)?.Item == item)
                count -= Take(slot, count);
        return true;
    }

    /// <summary>
    /// Puts a stack into another slot: onto one of the same item as far as there is room, and else both change places.
    /// Gives whether anything moved.
    /// </summary>
    public bool Move(int from, int to)
    {
        var (stack, other) = (At(from), At(to));
        if (from == to || stack == null || to < 1 || to > Size) return false;
        var room = other?.Item == stack.Item ? most(stack.Item) - other.Count : 0;
        if (room > 0)
            other.Count += Take(from, room);
        else
            (stacks[from - 1], stacks[to - 1]) = (other, stack);
        return true;
    }

    /// <summary>Puts half of a stack into the first empty slot, and gives that slot, or 0.</summary>
    public int Split(int from)
    {
        var stack = At(from);
        var slot = Array.IndexOf(stacks, null) + 1;
        if (stack == null || stack.Count < 2 || slot == 0) return 0;
        var item = stack.Item;
        stacks[slot - 1] = new Stack { Item = item, Count = Take(from, stack.Count / 2) };
        return slot;
    }

    /// <summary>All stacks as a list that Save.Write can keep.</summary>
    public List<object> Pack()
    {
        var list = new List<object>();
        for (var slot = 1; slot <= Size; slot++)
            if (At(slot) is { } stack)
                list.Add(new { slot, item = stack.Item, count = stack.Count });
        return list;
    }

    /// <summary>
    /// Fills the slots from such a list. What no longer fits, because the game got fewer slots or smaller stacks since
    /// then, goes where there is room.
    /// </summary>
    public void Unpack(Data list)
    {
        Clear();
        var rest = new List<(string Item, int Count)>();
        for (var index = 0; index < list.Count; index++)
        {
            var (slot, item, count) = ((int)list[index]["slot"].Number, list[index]["item"].Text, (int)list[index]["count"].Number);
            var step = Math.Min(count, most(item));
            if (slot >= 1 && slot <= Size && At(slot) == null && step > 0)
            {
                stacks[slot - 1] = new Stack { Item = item, Count = step };
                count -= step;
            }
            if (count > 0) rest.Add((item, count));
        }
        foreach (var (item, count) in rest) Add(item, count);
    }
}
