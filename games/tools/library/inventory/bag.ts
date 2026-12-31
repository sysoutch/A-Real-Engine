// What is in the slots of an inventory, and nothing about how it looks. Slots are
// counted from 1.
export type Stack = { item: string; count: number };
export type Kept = { slot: number; item: string; count: number };

export class Bag {
	size: number;
	most: (item: string) => number;
	stacks: (Stack | null)[] = [];

	// `most` says how many of an item fit into one slot.
	constructor(size: number, most: (item: string) => number) {
		this.size = size;
		this.most = most;
		this.empty();
	}

	empty(): void {
		this.stacks = Array.from({ length: this.size }, () => null);
	}

	at(slot: number): Stack | null {
		return this.stacks[slot - 1] ?? null;
	}

	put(slot: number, stack: Stack | null): void {
		this.stacks[slot - 1] = stack;
	}

	count(item: string): number {
		return this.stacks.reduce((sum, stack) => sum + (stack?.item === item ? stack.count : 0), 0);
	}

	// Puts things in: first onto stacks of the same item, then into empty slots.
	// Gives how many had no room.
	add(item: string, count: number): number {
		const most = this.most(item);
		for (const stack of this.stacks) {
			if (stack?.item === item && count > 0) {
				const step = Math.min(count, Math.max(0, most - stack.count));
				stack.count += step;
				count -= step;
			}
		}
		for (let slot = 1; slot <= this.size; slot++) {
			if (!this.at(slot) && count > 0 && most > 0) {
				const step = Math.min(count, most);
				this.put(slot, { item, count: step });
				count -= step;
			}
		}
		return count;
	}

	// Takes things out of a slot. Gives how many there were.
	take(slot: number, count: number): number {
		const stack = this.at(slot);
		if (!stack) return 0;
		const step = Math.max(0, Math.min(count, stack.count));
		stack.count -= step;
		if (stack.count === 0) this.put(slot, null);
		return step;
	}

	// Takes things out wherever they are, the last slots first. All of them or, if
	// there are not enough, none. Gives whether it did.
	remove(item: string, count: number): boolean {
		if (count < 0 || this.count(item) < count) return false;
		for (let slot = this.size; slot >= 1; slot--) {
			if (this.at(slot)?.item === item) count -= this.take(slot, count);
		}
		return true;
	}

	// Puts a stack into another slot: onto one of the same item as far as there is room,
	// and else both change places. Gives whether anything moved.
	move(from: number, to: number): boolean {
		const stack = this.at(from);
		const other = this.at(to);
		if (from === to || !stack || to < 1 || to > this.size) return false;
		const room = other?.item === stack.item ? this.most(stack.item) - other.count : 0;
		if (other && room > 0) {
			other.count += this.take(from, room);
		} else {
			this.put(from, other);
			this.put(to, stack);
		}
		return true;
	}

	// Puts half of a stack into the first empty slot, and gives that slot, or null.
	split(from: number): number | null {
		const stack = this.at(from);
		const slot = this.stacks.indexOf(null) + 1;
		if (!stack || stack.count < 2 || slot === 0) return null;
		this.put(slot, { item: stack.item, count: this.take(from, Math.floor(stack.count / 2)) });
		return slot;
	}

	// All stacks as a list that save.write can keep.
	pack(): Kept[] {
		return this.stacks.flatMap((stack, index) => (stack ? [{ slot: index + 1, item: stack.item, count: stack.count }] : []));
	}

	// Fills the slots from such a list. What no longer fits, because the game got fewer slots
	// or smaller stacks since then, goes where there is room.
	unpack(list: Kept[]): void {
		this.empty();
		const rest: Stack[] = [];
		for (const { slot, item, count } of list) {
			const most = this.most(item);
			let left = count;
			if (slot >= 1 && slot <= this.size && !this.at(slot) && most > 0) {
				const step = Math.min(left, most);
				this.put(slot, { item, count: step });
				left -= step;
			}
			if (left > 0) rest.push({ item, count: left });
		}
		for (const { item, count } of rest) this.add(item, count);
	}
}
