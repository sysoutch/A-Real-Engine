-- One gun that melts in four ways. It holds itself: in front of the camera when
-- the game looks through the player's eyes, and else in the player's right hand.
-- Everything with the component Meltable melts.
--
-- Mouse: left button. Keys: 1 to 4, and Q for the next way. Gamepad: right
-- trigger, and Y. Fingers: the buttons that it brings along.
local Gun = {
	who = "Player", -- who holds it
	aim_at_mouse = true, -- while the mouse is free, as in games seen from above
	kind = 1, -- what it starts with, from 1 to 4
	next_key = "q",
	screen = true, -- shows the crosshair and the buttons
}

local KINDS = {
	{ kind = "HeatBeam", look = "heat beam", name = "Heat beam" },
	{ kind = "Laser", look = "cutting laser", name = "Cutting laser" },
	{ kind = "Plasma", look = "plasma cannon", name = "Plasma cannon" },
	{ kind = "Thermite", look = "thermite launcher", name = "Thermite launcher" },
}
local AT_EYES = vec(0.2, -0.17, -0.42)
local IN_HAND = vec(0.3, -0.12, -0.45)
local HAND_SIZE = 1.5 -- larger from afar
local GRIP = vec(0, -0.05, 0.06)
local NEAR = 1.3 -- meters from the player to a camera that is in their eyes
local FAINT = 0.45

-- The part of an object that has this name.
local function part(object, name)
	for _, child in ipairs(object.children) do
		if child.name == name then
			return child
		end
	end
end

-- The figure with hands inside of an object, if there is one.
local function figure(object)
	if object:get("Limbs") then
		return object
	end
	for _, child in ipairs(object.children) do
		local found = figure(child)
		if found then
			return found
		end
	end
end

function Gun:start()
	self.raise = 1
	if self.screen then
		self.shown = spawn("library/melt-gun/screen.prefab.ron")
		self.shown.parent = self.entity -- goes when the gun goes
		self.fire = part(part(self.shown, "Touch"), "Melt fire")
		self.slots = part(self.shown, "Ways").children
	end
	self:choose(self.kind)
end

function Gun:choose(number)
	self.kind = (number - 1) % #KINDS + 1
	local chosen = KINDS[self.kind]
	self.entity:set("MeltWeapon", { kind = chosen.kind })
	self.aim = nil
	self.entity:set("MeshRenderer", { mesh = chosen.look, material = chosen.look })
	self.raise = 1
	if self.screen then
		part(self.shown, "Way").text = chosen.name
		for index, slot in ipairs(self.slots) do
			slot.opacity = index == self.kind and 1 or FAINT
		end
	end
end

-- One of the buttons for the ways, which are inside of the gun.
function Gun:on_click(button)
	for index, slot in ipairs(self.slots or {}) do
		if slot == button then
			self.pressed = index
		end
	end
end

-- Which way somebody asks for, or nil.
function Gun:asked()
	local pressed = self.pressed
	self.pressed = nil
	for index in ipairs(KINDS) do
		if pressed == index or input.key_pressed(tostring(index)) then
			return index
		end
	end
	if input.key_pressed(self.next_key) or input.pad_pressed("y") then
		return self.kind + 1
	end
end

function Gun:update(dt)
	local camera, player = find_with("Camera")[1], find(self.who)
	if not camera then
		return
	end
	local way = self:asked()
	if way and way ~= self.kind then
		self:choose(way)
		audio.play("click", { volume = 0.4, pitch = 0.8 })
	end
	if self.screen then
		local fingers = input.touch()
		part(self.shown, "Touch").visible = fingers
		melt.hold(self.entity, fingers and self.fire.held)
		for _, slot in ipairs(self.slots) do
			part(slot, "Key").visible = not fingers
		end
	end
	self:hold(camera, player, dt)
end

-- At the middle of the screen, or at the mouse if that is what the player moves.
function Gun:aims(through_eyes)
	local free = self.aim_at_mouse and not through_eyes and not input.mouse_locked() and not input.touch()
	local aim = free and "Mouse" or "View"
	if self.aim ~= aim then
		self.aim = aim
		self.entity:set("MeltWeapon", { aim = aim })
		if self.screen then
			part(self.shown, "Crosshair").visible = not free
		end
	end
end

function Gun:hold(camera, player, dt)
	-- Comes up from below after a change.
	self.raise = math.max(0, self.raise - dt * 5)
	local low = vec(0, self.raise * self.raise * 0.25, 0)
	local through_eyes = not player or (camera.world_position - player.world_position):length() < NEAR
	local holder = through_eyes and camera or player.children[1] or player
	if self.holder ~= holder then
		self.holder = holder
		self.entity.parent = holder
		self.entity.rotation = vec()
		local body = player and figure(player)
		if body and through_eyes then
			body:let_go("Hand right")
		elseif body then
			body:reach("Hand right", self.entity, { at = GRIP })
		end
	end
	if through_eyes then
		-- Nearer to the middle on a phone that is held upright.
		local size = ui.size()
		self.entity.scale = vec(1, 1, 1)
		self.entity.position = vec(AT_EYES.x * math.min(1, size.x / size.y), AT_EYES.y, AT_EYES.z) - low
	else
		self.entity.scale = vec(HAND_SIZE, HAND_SIZE, HAND_SIZE)
		self.entity.position = IN_HAND - low
		local target = melt.target(self.entity)
		if target then
			self.entity:look_at(target.point)
		else
			self.entity.rotation = vec()
		end
	end
	self:aims(through_eyes)
end

return Gun
