-- The inventory of the player: a window with slots, and a quick bar at the bottom of the screen.
-- What items there are is in items.prefab.ron. bag.lua keeps what is in the slots.
--
-- Other scripts can use it, slots are counted from 1 and the quick bar has the first ones:
--   local bag = find("Inventory"):script("inventory")
--   bag:add("Bread", 2)      gives how many had no room
--   bag:remove("Key", 1)     gives whether there were enough
--   bag:count("Coin"), bag:use(slot), bag:drop(slot, count), bag:move(from, to), bag:split(slot),
--   bag:open(), bag:close(), bag:save(), bag:load() and bag:clear()
-- In another language, send the same: find("Inventory").send("add", "Bread", 2).
--
-- The scripts of the player can have these functions:
--   on_inventory(item, count)   there are now so many of an item
--   on_hold_item(item)          the chosen slot of the quick bar has this now, or "" for nothing
--   and what the items name in `does`, such as heal(amount, item)
local Bag = require("library/inventory/bag")

local Inventory = {
	who = "Player", -- whose it is
	slots = 24, -- with those of the quick bar
	quick = 6, -- slots in the quick bar, at most 9
	items = "library/inventory/items.prefab.ron", -- what there is
	key = "i", -- opens and closes the window
	pad_open = "right stick", -- the same on a gamepad: press the stick
	pad_use = "b", -- uses what is chosen in the quick bar. The shoulder buttons choose
	save_as = "", -- a name, such as inventory, keeps everything for the next time
	volume = 0.6, -- of its sounds
}

local HOME = "library/inventory/"
-- What an item is if its object does not say so. The same as in item.lua.
local USUAL = {
	about = "", icon = "package", color = vec(0.3, 0.3, 0.3), most = 10, does = "", amount = 1, used_up = true,
	pickup = HOME .. "pickup.prefab.ron",
}
-- What is shown while nothing is chosen.
local NOTHING = { icon = "backpack", color = vec(0.3, 0.3, 0.3) }
-- In the window, for the slot under the mouse or the one that keys chose.
local USE = { key = "f", pad = "y" }
local SPLIT = { key = "x", pad = "x" }
local DROP = { key = "q", pad = "right trigger" }

-- Sizes, in units of the interface. The slots are those of slot.prefab.ron.
local SLOT, GAP, EDGE, COLUMNS = 72, 10, 10, 6
local MOST_ROWS = 3 -- the others are reached by scrolling
local PADDING, HEAD, SPACE = vec(28, 24), 64, 24
local LINE, HELP = 27, 32 -- a line of text, and the row of keys
local DETAILS, LOW = vec(280, 437), 309 -- low if its buttons are beside each other
local BUTTON, BETWEEN, INSIDE = 52, 12, 20 -- the buttons there
local SMALL, SMALL_ICON = 60, 28 -- a slot of the quick bar on the screen
local LIFTED = vec(-22, -84) -- what a finger pulls is seen above it, not below it
local ABOVE_FINGERS = 260 -- on a phone held upright, the buttons for fingers are below
local DROP_AHEAD, DROP_DEPTH = 1.2, 4
local NOTE_SECONDS = 1.6

-- The part with this name, somewhere inside.
local function part(object, name)
	for _, child in ipairs(object.children) do
		local found = child.name == name and child or part(child, name)
		if found then
			return found
		end
	end
end

------------------------------------------------------------------------ start

function Inventory:start()
	self:prepare()
end

-- Others may ask before this script has started.
function Inventory:prepare()
	if self.bag then
		return
	end
	self.quick = math.max(0, math.min(9, self.quick, self.slots))
	self.known = self:read_items()
	self.bag = Bag.new(self.slots, function(item)
		return self.known[item] and self.known[item].most or 0
	end)
	self.told, self.held, self.quick_now = {}, "", 1
	self.left, self.lying, self.next_id = {}, {}, 1
	self:build()
	self:load()
end

-- Each object of the prefab is an item, with its fields below Scripts.
function Inventory:read_items()
	local known, shelf = {}, spawn(self.items)
	for _, object in ipairs(shelf.children) do
		local item = {}
		for field, value in pairs(USUAL) do
			item[field] = value
		end
		for _, script in ipairs(object:get("Scripts") or {}) do
			for field, value in pairs(script.values) do
				item[field] = value.value
			end
		end
		item.most = math.max(1, math.floor(item.most))
		known[object.name] = item
	end
	shelf:destroy()
	return known
end

function Inventory:build()
	local screen = spawn(HOME .. "screen.prefab.ron")
	screen.parent = self.entity -- goes when the inventory goes
	self.screen, self.window, self.bar = screen, part(screen, "Window"), part(screen, "Bar")
	self.note, self.pulling = part(screen, "Note"), part(screen, "Pulled")
	self.picture, self.title = part(screen, "Item picture"), part(screen, "Item name")
	self.about, self.help = part(screen, "About"), part(screen, "Help")
	self.actions = part(screen, "Actions")
	self.buttons = { use = part(screen, "Use"), split = part(screen, "Split"), drop = part(screen, "Drop") }
	self.keys = { part(part(screen, "Open"), "Key") } -- the signs with a key on them
	self.cells, self.shown, self.number = {}, {}, {}
	local grid, quick = part(screen, "Slots"), part(screen, "Quick slots")
	for slot = 1, self.slots do
		self.cells[slot] = self:cell(slot, slot <= self.quick and quick or grid)
	end
	self.small = {}
	for slot = 1, self.quick do
		local cell = self:cell(slot, part(screen, "Bar slots"))
		cell:set("UiElement", { size = vec(SMALL, SMALL) })
		part(cell, "Picture"):set("UiIcon", { size = SMALL_ICON })
		-- Keys and gamepads control the game while the window is closed.
		cell:set("UiButton", { keyboard = false })
		self.small[slot] = cell
	end
	self.keys[1].text = self.key:upper()
	part(screen, "Quick title").visible = self.quick > 0
	quick.visible, grid.visible = self.quick > 0, self.slots > self.quick
end

function Inventory:cell(slot, parent)
	local cell = spawn(HOME .. "slot.prefab.ron")
	cell.parent = parent
	self.number[cell] = slot
	local key = part(cell, "Key")
	key.text = slot <= self.quick and tostring(slot) or ""
	self.keys[#self.keys + 1] = key
	return cell
end

-------------------------------------------------------------- for other scripts

function Inventory:add(item, count)
	self:prepare()
	local wanted = math.floor(count or 1)
	if not self.known[item] then
		print("There is no item `" .. tostring(item) .. "` in " .. self.items)
		return wanted
	end
	local left = self.bag:add(item, wanted)
	if left < wanted then
		self:changed()
	end
	return left
end

function Inventory:remove(item, count)
	self:prepare()
	local done = self.bag:remove(item, math.floor(count or 1))
	if done then
		self:changed()
	end
	return done
end

function Inventory:count(item)
	self:prepare()
	return self.bag:count(item)
end

function Inventory:move(from, to)
	self:prepare()
	local done = self.bag:move(from, to)
	if done then
		self:changed()
	end
	return done
end

-- Puts half of a stack into an empty slot.
function Inventory:split(slot)
	self:prepare()
	local to = self.bag:split(slot)
	if to then
		self:changed()
	elseif self.bag:at(slot) and self.bag:at(slot).count > 1 then
		self:say("There is no empty slot")
	end
	return to
end

-- Calls what the item does in the scripts of the player. Gives whether it does anything.
function Inventory:use(slot)
	self:prepare()
	local stack, player = self.bag:at(slot), find(self.who)
	local item = stack and self.known[stack.item]
	if not item or item.does == "" or not player then
		return false
	end
	local name = stack.item
	if item.used_up then
		self.bag:take(slot, 1)
	end
	self:changed()
	self:sound("use")
	player:send(item.does, item.amount, name)
	return true
end

-- Puts things on the ground in front of the player: so many of a slot, or all of it.
function Inventory:drop(slot, count)
	self:prepare()
	local stack, player = self.bag:at(slot), find(self.who)
	if not stack or not player then
		return false
	end
	local name = stack.item
	local dropped = self.bag:take(slot, math.floor(count or stack.count))
	if dropped == 0 then
		return false
	end
	local one = {
		id = "dropped " .. self.next_id, scene = scene.name(), item = name, count = dropped, place = self:ground(player),
	}
	self.next_id = self.next_id + 1
	self.lying[#self.lying + 1] = one
	self:lay(one)
	self:changed()
	self:sound("drop")
	return true
end

function Inventory:open()
	self:prepare()
	if self.window.visible then
		return
	end
	self.window.visible, self.chosen, self.pulled = true, nil, nil
	self.dirty = true
end

function Inventory:close()
	self:prepare()
	if self.window.visible then
		self.window.visible = false
		self:closed()
	end
end

function Inventory:toggle()
	self:prepare()
	if self.window.visible then
		self:close()
	else
		self:open()
	end
end

-- Forgets everything, also what was saved, for a new game.
function Inventory:clear()
	self:prepare()
	self.bag:unpack({})
	self.left, self.lying = {}, {}
	self:changed()
end

function Inventory:save()
	self:prepare()
	if self.save_as ~= "" then
		save.write(self.save_as, {
			slots = self.bag:pack(), left = self.left, lying = self.lying, next_id = self.next_id,
		})
	end
	self.unsaved = false
end

-- Back to what was saved last, if anything was.
function Inventory:load()
	self:prepare()
	local saved = self.save_as ~= "" and save.read(self.save_as)
	if saved then
		self.bag:unpack(saved.slots)
		self.left, self.lying, self.next_id = saved.left, saved.lying, saved.next_id
		for _, one in ipairs(self.lying) do
			if one.scene == scene.name() and not find(one.id) then
				self:lay(one)
			end
		end
	end
	self:changed()
	self.unsaved = false
end

------------------------------------------------------- what lies on the ground

local function by_id(list, id)
	for index, one in ipairs(list) do
		if one.id == id then
			return one, index
		end
	end
end

-- A pickup came into the scene. Tells it what the player took of it in a saved game.
function Inventory:found(pickup, id)
	self:prepare()
	local one = by_id(self.left, id)
	if one then
		pickup:send("keep", one.count)
	end
end

-- The player stands at a pickup.
function Inventory:offer(pickup, id, item, count)
	local left = self:add(item, count)
	if left < count then
		self:say(("+%d  %s"):format(count - left, item))
		self:sound("taken")
		self:remember(id, left)
	else
		self:say("The inventory is full")
	end
	pickup:send("keep", left)
end

function Inventory:remember(id, left)
	local one, index = by_id(self.lying, id)
	if not one then
		one = by_id(self.left, id)
		if one then
			one.count = left
		else
			self.left[#self.left + 1] = { id = id, count = left }
		end
	elseif left > 0 then
		one.count = left
	else
		table.remove(self.lying, index)
	end
	self.unsaved = true
end

function Inventory:lay(one)
	local flat = self:is_flat()
	local item = self.known[one.item]
	if not item then
		return -- the game no longer has it
	end
	local file = flat and USUAL.pickup or item.pickup
	local pickup = spawn(file, one.place)
	pickup.name = one.id
	pickup:send("dropped", one.id, one.item, one.count)
end

function Inventory:is_flat()
	local player = find(self.who)
	return player ~= nil and player:get("Dimension") == "D2"
end

-- Where something lands that the player drops.
function Inventory:ground(player)
	local at = player.world_position
	if self:is_flat() then
		return at
	end
	local ahead = player.forward
	ahead = vec(ahead.x, 0, ahead.z):normalized()
	if not physics.raycast(at, ahead, DROP_AHEAD, player) then
		at = at + ahead * DROP_AHEAD
	end
	local hit = physics.raycast(at, vec(0, -1, 0), DROP_DEPTH, player)
	return hit and hit.point or at
end

-- A pickup in 2D asks for the icon of its item.
function Inventory:name_sign(sign, item)
	self:prepare()
	self:draw(sign, self.known[item] or USUAL)
end

---------------------------------------------------------------- every picture

function Inventory:update(dt)
	self:fit()
	self:look_at_device()
	local is_open = self.window.visible
	if self.was_open and not is_open then
		self:closed() -- with Escape, B or the button in the corner
	end
	self.was_open = is_open
	if input.key_pressed(self.key) or input.pad_pressed(self.pad_open) then
		if is_open or dt > 0 then
			self:toggle()
		end
	elseif is_open then
		self:use_window()
	elseif dt > 0 then -- not behind a pause menu
		self:use_bar()
	end
	if self.dirty then
		self.dirty = false
		self:show()
	end
	if self.unsaved then
		self:save()
	end
end

function Inventory:closed()
	self.was_open, self.chosen, self.pulled, self.target = false, nil, nil, nil
	self.pulling.visible = false
	self.dirty = true
end

function Inventory:use_bar()
	for slot = 1, self.quick do
		if input.key_pressed(tostring(slot)) then
			self:pick(slot)
		end
	end
	if self.quick == 0 then
		return
	end
	local step = (input.pad_pressed("right bumper") and 1 or 0) - (input.pad_pressed("left bumper") and 1 or 0)
	if step ~= 0 then
		self.quick_now = (self.quick_now - 1 + step) % self.quick + 1
		self.dirty = true
	end
	if input.pad_pressed(self.pad_use) then
		self:use(self.quick_now)
	end
end

-- Chooses a slot of the quick bar, and uses what is in it.
function Inventory:pick(slot)
	self.quick_now, self.dirty = slot, true
	self:use(slot)
end

-- The slot under the mouse or a finger, or the one that keys or a gamepad chose. If a mouse lies still on
-- another one, the one that came last counts.
function Inventory:under()
	local before, now, under, fingers = self.over or {}, {}, nil, input.touch()
	for slot, cell in ipairs(self.cells) do
		if cell.hovered or fingers and cell.held then
			now[slot] = true
			if not under or not before[slot] or (slot == self.pointed and before[under]) then
				under = slot
			end
		end
	end
	self.over = now
	return under
end

local function asked(what)
	return input.key_pressed(what.key) or input.pad_pressed(what.pad)
end

function Inventory:use_window()
	local under = self:under()
	self:pull(under)
	if under ~= self.pointed then
		self.pointed, self.dirty = under, true
	end
	if not under then
		return
	end
	if asked(USE) then
		self:use(under)
	elseif asked(SPLIT) or input.mouse_pressed("right") then
		self:split(under)
	elseif asked(DROP) then
		self:drop(under)
	end
	for slot = 1, self.quick do
		if input.key_pressed(tostring(slot)) then
			self:move(under, slot)
		end
	end
end

-- Where the mouse is, in units of the interface.
local function on_screen()
	return input.cursor() * (ui.size().x / math.max(1, camera.pixels().x))
end

-- How far the mouse or a finger that holds a slot is from its middle. A finger on a button does not
-- move the cursor.
local function way(cell)
	local at = cell.held_at or vec(0, 0)
	return vec(at.x, -at.y) * (SLOT / 2)
end

-- A stack goes along with the mouse or a finger that holds it, and into the slot where it is let go.
function Inventory:pull(under)
	if self.pulled and not self.cells[self.pulled].held then
		-- A finger that is gone is on nothing any more, so what it was on last counts.
		local from, to = self.pulled, under
		if input.touch() then
			to = self.target
		end
		self.pulled, self.target, self.pulling.visible, self.dirty = nil, nil, false, true
		if to and to ~= from then
			self.chosen = nil
			self:move(from, to)
		end
	end
	if not self.pulled and under and self.cells[under].held and self.bag:at(under) then
		self.pulled, self.middle = under, on_screen() - way(self.cells[under])
		self:draw(self.pulling, self.known[self.bag:at(under).item])
	end
	if self.pulled then
		local over = self.cells[self.pulled].held_over
		local target = over and over ~= self.cells[self.pulled] and self.number[over] or nil
		if target ~= self.target then
			self.target, self.dirty = target, true
		end
		local at = self.middle + way(self.cells[self.pulled])
		local away = under ~= self.pulled
		if input.touch() then
			at, away = at + LIFTED, over ~= self.cells[self.pulled]
		end
		self.pulling:set("UiElement", { position = at, visible = away })
	end
end

function Inventory:on_click(button)
	local slot = self.number[button]
	if button.name == "Open" then
		self:open()
	elseif button == self.buttons.use then
		self:use(self.chosen)
	elseif button == self.buttons.split then
		self:split(self.chosen)
	elseif button == self.buttons.drop then
		self:drop(self.chosen)
	elseif slot and self.small[slot] == button then
		self:pick(slot)
	elseif slot then
		self:choose(slot)
	end
end

-- The first slot is what to move, and the second one where to. With a mouse or a finger, another
-- item is chosen instead, because those can pull a stack onto it.
function Inventory:choose(slot)
	local from, stack = self.chosen, self.bag:at(slot)
	self.chosen = nil
	if from and from ~= slot and (not stack or stack.item == self.bag:at(from).item or self.cells[slot].focused) then
		self:move(from, slot)
	elseif stack and from ~= slot then
		self.chosen = slot
	end
	self.dirty = true
end

------------------------------------------------------------------- how it looks

-- After every change: shows it, tells the player, and saves it.
function Inventory:changed()
	self.dirty, self.unsaved = true, true
	if self.chosen and not self.bag:at(self.chosen) then
		self.chosen = nil
	end
	local player = find(self.who)
	if not player then
		return
	end
	for item in pairs(self.known) do
		local count = self.bag:count(item)
		if count ~= (self.told[item] or 0) then
			self.told[item] = count
			player:send("on_inventory", item, count)
		end
	end
end

function Inventory:draw(object, item)
	object:set("UiIcon", { name = item and item.icon or "", color = item and item.color or nil })
end

function Inventory:show_cell(cell, stack, on)
	local looks = stack and stack.item .. " " .. stack.count or ""
	cell.on = on
	if self.shown[cell] == looks then
		return
	end
	self.shown[cell] = looks
	self:draw(part(cell, "Picture"), stack and self.known[stack.item])
	part(cell, "Count").text = stack and stack.count > 1 and tostring(stack.count) or ""
end

function Inventory:show()
	for slot, cell in ipairs(self.cells) do
		self:show_cell(cell, self.bag:at(slot), slot == self.chosen or slot == self.target)
	end
	for slot, cell in ipairs(self.small) do
		self:show_cell(cell, self.bag:at(slot), slot == self.quick_now)
	end
	self.bar.visible = not self.window.visible
	self:show_details()

	local stack, player = self.bag:at(self.quick_now), find(self.who)
	local held = self.quick > 0 and stack and stack.item or ""
	if held ~= self.held and player then
		self.held = held
		player:send("on_hold_item", held)
	end
end

-- What was chosen, or else what the mouse is on.
function Inventory:show_details()
	local chosen = self.chosen and self.bag:at(self.chosen)
	local stack = chosen or self.pointed and self.bag:at(self.pointed)
	local item = stack and self.known[stack.item]
	self:draw(self.picture, item or NOTHING)
	self.title.text = stack and stack.item or "Nothing chosen"
	self.about.text = item and item.about or "Choose a stack, or pull it to another slot."
	self.buttons.use.enabled = chosen ~= nil and item.does ~= ""
	self.buttons.split.enabled = chosen ~= nil and chosen.count > 1
	self.buttons.drop.enabled = chosen ~= nil
end

-- Shows the keys or the buttons of what the player uses. Fingers have none.
function Inventory:look_at_device()
	local device = input.touch() and "fingers" or actions.scheme() == "Gamepad" and "pad" or "keys"
	if self.device == device then
		return
	end
	self.device = device
	for _, key in ipairs(self.keys) do
		key.visible = device == "keys"
	end
	local help = {
		{ USE.key:upper(), "Use" }, { SPLIT.key:upper(), "Split" }, { DROP.key:upper(), "Drop" }, { "1 - " .. self.quick, "Quick bar" },
	}
	if device == "pad" then
		help = { { "Y", "Use" }, { "X", "Split" }, { "RT", "Drop" }, { "B", "Close" } }
	end
	for index, words in ipairs(help) do
		local one = part(self.help, "Help " .. index)
		one.visible = device ~= "fingers" and (index < 4 or device == "pad" or self.quick > 0)
		part(one, "Key").text, part(one, "What").text = words[1], words[2]
	end
	part(self.help, "Finger help").visible = device == "fingers"
end

-- A short line above the quick bar.
function Inventory:say(text)
	self.note.text, self.note.visible = text, true
	if self.fading then
		self:cancel(self.fading)
	end
	self.fading = self:after(NOTE_SECONDS, function()
		self.note.visible = false
	end)
end

function Inventory:sound(name)
	audio.play(HOME .. name .. ".wav", { volume = self.volume, variation = 0.05 })
end

local function high(rows)
	return rows > 0 and rows * SLOT + (rows - 1) * GAP + 2 * EDGE or 0
end

-- Wide screens have what was chosen beside the slots, and high ones below them.
function Inventory:fit()
	local size, fingers = ui.size(), input.touch()
	if self.size == size and self.fingers == fingers then
		return
	end
	self.size, self.fingers, self.dirty = size, fingers, true
	local grid = high(math.min(MOST_ROWS, math.ceil((self.slots - self.quick) / COLUMNS)))
	local quick = high(math.ceil(self.quick / COLUMNS))
	local left = vec(COLUMNS * SLOT + (COLUMNS - 1) * GAP + 2 * EDGE, grid + (quick > 0 and quick + LINE + 2 * GAP or 0) + GAP + HELP)
	local is_wide = size.x >= left.x + SPACE + DETAILS.x + 2 * PADDING.x + 2 * EDGE
	local content = is_wide and vec(left.x + SPACE + DETAILS.x, math.max(left.y, DETAILS.y))
		or vec(left.x, left.y + SPACE + LOW)
	local tall = math.min(content.y + HEAD + 2 * PADDING.y, size.y - 2 * EDGE)

	self.window:set("UiElement", { size = vec(content.x + 2 * PADDING.x, tall) })
	part(self.screen, "Content"):set("UiList", { direction = is_wide and "Right" or "Down" })
	part(self.screen, "Left"):set("UiElement", { size = vec(left.x, left.y) })
	part(self.screen, "Slots"):set("UiElement", { size = vec(left.x, grid) })
	part(self.screen, "Quick slots"):set("UiElement", { size = vec(left.x, quick) })
	part(self.screen, "Details"):set("UiElement", { size = is_wide and DETAILS or vec(left.x, LOW) })
	self.actions:set("UiElement", { size = vec(0, is_wide and 3 * BUTTON + 2 * BETWEEN or BUTTON) })
	self.actions:set("UiList", { direction = is_wide and "Down" or "Right", align = is_wide and "Stretch" or "Center" })
	for _, button in pairs(self.buttons) do
		button:set("UiElement", { size = vec(is_wide and 0 or (left.x - 2 * INSIDE - 2 * BETWEEN) / 3, BUTTON) })
	end
	local up = fingers and size.y > size.x and ABOVE_FINGERS or 16
	self.bar:set("UiElement", { position = vec(0, -up) })
	self.note:set("UiElement", { position = vec(0, -up - SMALL - 20) })
end

return Inventory
