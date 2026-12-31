-- What is in the slots of an inventory, and nothing about how it looks. Slots are
-- counted from 1. A stack is a table with `item`, its name, and `count`.
local Bag = {}
Bag.__index = Bag

-- `most` is a function that says how many of an item fit into one slot.
function Bag.new(size, most)
	local stacks = {}
	for slot = 1, size do
		stacks[slot] = false
	end
	return setmetatable({ size = size, most = most, stacks = stacks }, Bag)
end

-- The stack in a slot, or nil.
function Bag:at(slot)
	return self.stacks[slot] or nil
end

function Bag:count(item)
	local sum = 0
	for _, stack in ipairs(self.stacks) do
		if stack and stack.item == item then
			sum = sum + stack.count
		end
	end
	return sum
end

-- Puts things in: first onto stacks of the same item, then into empty slots.
-- Gives how many had no room.
function Bag:add(item, count)
	local most = self.most(item)
	for _, stack in ipairs(self.stacks) do
		if stack and stack.item == item and count > 0 then
			local step = math.min(count, math.max(0, most - stack.count))
			stack.count, count = stack.count + step, count - step
		end
	end
	for slot = 1, self.size do
		if not self.stacks[slot] and count > 0 and most > 0 then
			local step = math.min(count, most)
			self.stacks[slot], count = { item = item, count = step }, count - step
		end
	end
	return count
end

-- Takes things out of a slot. Gives how many there were.
function Bag:take(slot, count)
	local stack = self:at(slot)
	if not stack then
		return 0
	end
	local step = math.max(0, math.min(count, stack.count))
	stack.count = stack.count - step
	if stack.count == 0 then
		self.stacks[slot] = false
	end
	return step
end

-- Takes things out wherever they are, the last slots first. All of them or, if
-- there are not enough, none. Gives whether it did.
function Bag:remove(item, count)
	if count < 0 or self:count(item) < count then
		return false
	end
	for slot = self.size, 1, -1 do
		local stack = self:at(slot)
		if stack and stack.item == item then
			count = count - self:take(slot, count)
		end
	end
	return true
end

-- Puts a stack into another slot: onto one of the same item as far as there is room,
-- and else both change places. Gives whether anything moved.
function Bag:move(from, to)
	local stack, other = self:at(from), self:at(to)
	if from == to or not stack or to < 1 or to > self.size then
		return false
	end
	local room = other and other.item == stack.item and self.most(stack.item) - other.count or 0
	if room > 0 then
		other.count = other.count + self:take(from, room)
	else
		self.stacks[from], self.stacks[to] = other or false, stack
	end
	return true
end

-- Puts half of a stack into the first empty slot, and gives that slot, or nil.
function Bag:split(from)
	local stack = self:at(from)
	if not stack or stack.count < 2 then
		return nil
	end
	for slot = 1, self.size do
		if not self.stacks[slot] then
			self.stacks[slot] = { item = stack.item, count = self:take(from, stack.count // 2) }
			return slot
		end
	end
	return nil
end

-- All stacks as a list that save.write can keep.
function Bag:pack()
	local list = {}
	for slot, stack in ipairs(self.stacks) do
		if stack then
			list[#list + 1] = { slot = slot, item = stack.item, count = stack.count }
		end
	end
	return list
end

-- Fills the slots from such a list. What no longer fits, because the game got fewer slots
-- or smaller stacks since then, goes where there is room.
function Bag:unpack(list)
	for slot = 1, self.size do
		self.stacks[slot] = false
	end
	local rest = {}
	for _, one in ipairs(list) do
		local slot, count, most = math.floor(one.slot), math.floor(one.count), self.most(one.item)
		if slot >= 1 and slot <= self.size and not self.stacks[slot] and most > 0 then
			local step = math.min(count, most)
			self.stacks[slot], count = { item = one.item, count = step }, count - step
		end
		if count > 0 and most > 0 then
			rest[#rest + 1] = { item = one.item, count = count }
		end
	end
	for _, one in ipairs(rest) do
		self:add(one.item, one.count)
	end
end

return Bag
