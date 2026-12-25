local Controls = require("controls")

-- Lets the player choose a car before driving, and again whenever they like.
-- Belongs to the object "Garage" of the interface. Its buttons are named like the
-- kinds of cars below, "Color 1" and so on. The engine builds each car from the
-- numbers of its component "Car", so there is no model to load.
local Garage = {
	key = "c", -- opens the choice again
	size = 1, -- of the cars in the world
	two_d = false, -- seen from above in a 2D game
	kind = "Kart", -- what is chosen first
	color = 1,
}

-- Sizes in meters. `physics` changes the component "CarPhysics" of the player, whose
-- fields are explained in the editor. `eyes` is where the camera is in first
-- person, above the ground and ahead of the middle: over the steering wheel of a
-- kart, and over the hood of the others.
local KINDS = {
	Kart = { size = vec(1.35, 1.05, 2), eyes = vec(0, 1.07, -0.25), open = true, stripes = "One", spoiler = true,
		physics = { top_speed = 19, acceleration = 11, grip = 2, stiffness = 2.6, travel = 0.09, lean = 0.12 } },
	Small = { size = vec(1.65, 1.48, 3.4), eyes = vec(0, 1.25, 0.95), rack = true,
		physics = { top_speed = 18, acceleration = 9, grip = 1.7, lean = 0.35, driven = "Front" } },
	Sports = { size = vec(1.92, 1.2, 4.3), eyes = vec(0, 1.12, 0.6), stripes = "Two", spoiler = true,
		physics = { top_speed = 25, acceleration = 13, grip = 1.95, stiffness = 2.2, travel = 0.1, lean = 0.2 } },
	["Off-road"] = { kind = "OffRoad", size = vec(1.85, 1.9, 3.9), eyes = vec(0, 1.55, 0.95), rack = true,
		physics = { top_speed = 17, acceleration = 12, grip = 1.6, travel = 0.24, stiffness = 1.2, lean = 0.4, driven = "All" } },
	Pickup = { size = vec(1.95, 1.8, 5), eyes = vec(0, 1.45, 1.5),
		physics = { top_speed = 20, acceleration = 8, grip = 1.45, travel = 0.18, stiffness = 1.3, drift = 0.3 } },
	Van = { size = vec(1.9, 2.15, 4.6), eyes = vec(0, 1.6, 2),
		physics = { top_speed = 16, acceleration = 6, grip = 1.45, travel = 0.16, stiffness = 1.2, lean = 0.5, driven = "Front" } },
}

-- What a kind does not say.
local USUAL = { stiffness = 1.5, travel = 0.14, lean = 0.35, drift = 0.4, steering = 34, driven = "Back" }
-- A 2D track is smaller, so everything on it is slower.
local SLOWER_2D = { top_speed = 0.56, acceleration = 0.56, grip = 0.8, steering = 0.6 }

-- As a color picker shows them: red, green and blue.
local COLORS = {
	{ 208, 42, 30 }, { 240, 122, 24 }, { 244, 194, 28 }, { 74, 148, 66 },
	{ 25, 163, 163 }, { 36, 83, 180 }, { 232, 112, 156 }, { 36, 40, 46 },
}
local LIGHT, DARK = { 240, 236, 226 }, { 36, 40, 46 }

-- The bars go from the slowest to the fastest car.
local BARS = {
	{ "Speed bar", "top_speed", 12, 25 },
	{ "Acceleration bar", "acceleration", 3, 13 },
	{ "Grip bar", "grip", 1.1, 2 },
}

-- Components store light, which is not what a color picker shows.
local function light(color)
	local function part(value)
		return (value / 255) ^ 2.2
	end
	return vec(part(color[1]), part(color[2]), part(color[3]))
end

-- How the kind that is chosen differs from the other buttons.
local CHOSEN = { raised = light({ 46, 78, 140 }), line = light({ 120, 170, 255 }), border = 3 }
local VIEWS = { "chase", "seat", "follow", "camera_2d" }

function Garage:start()
	self.player, self.car = find("Player"), find("Car")
	self.driver, self.camera = find("Driver"), find("Camera")
	self.choice, self.again = find("Choice"), find("Change car")
	self.game = find("Interface")
	self.lens = self.camera:get("Camera").projection
	self.angle = 215
	find(self.kind).on = true
	find("Color " .. self.color).on = true
	self:build()
	self:open(true)
	self:show_driver()
end

-- Between choosing and driving.
function Garage:open(on)
	self.choosing = on
	self.choice.visible, self.again.visible = on, not on
	self.game.visible = not on
	self.player:script("kart").active = not on
	if on then
		self.view = {}
		for _, name in ipairs(VIEWS) do
			local script = self.camera:script(name)
			if script and script.active then
				self.view = script
				script.active = false
			end
		end
		self.fresh = 3 -- frames until the panel is there and Enter means Drive
	else
		self.view.active = true
		ui.focus()
	end
	if self.two_d then
		-- Closer while choosing.
		self.lens.height = self.lens.height * (on and 0.5 or 2)
		self.camera:set("Camera", { projection = self.lens })
	end
end

-- Makes the car that is chosen.
function Garage:build()
	local kind, color = KINDS[self.kind], COLORS[self.color]
	local pale = self.color == 3
	self.car:set("Car", {
		kind = kind.kind or self.kind,
		width = kind.size.x, height = kind.size.y, length = kind.size.z,
		color = light(color), accent = light(pale and DARK or LIGHT),
		stripes = kind.stripes or "None", spoiler = kind.spoiler or false, rack = kind.rack or false,
	})

	-- What it bumps into things with is as long and wide as the car.
	local box = self.player:get("Collider").shape
	local long = kind.size.z * self.size
	box.size = self.two_d and vec(kind.size.x * self.size, long, 1) or vec(kind.size.x, box.size.y, long)
	self.player:set("Collider", { shape = box })

	local physics = {}
	for name, value in pairs(USUAL) do
		physics[name] = value
	end
	for name, value in pairs(kind.physics) do
		local slower = self.two_d and SLOWER_2D[name]
		physics[name] = slower and value * slower or value
	end
	self.player:set("CarPhysics", physics)
	local seat = self.camera:script("seat")
	if seat then
		seat.height, seat.ahead = kind.eyes.y + self.car.position.y, kind.eyes.z
	end

	for _, bar in ipairs(BARS) do
		local name, value, low, high = bar[1], kind.physics[bar[2]], bar[3], bar[4]
		find(name).value = (value - low) / (high - low)
	end
	for name in pairs(KINDS) do
		local button = find(name)
		button:remove("UiTheme")
		if name == self.kind then
			button:set("UiTheme", CHOSEN)
		end
	end
	for index = 1, #COLORS do
		find("Color " .. index).icon = index == self.color and "check" or ""
	end
end

-- One row of buttons on a wide screen, two on a narrow one.
function Garage:arrange()
	local screen = ui.size()
	if self.screen and self.screen == screen.x then
		return
	end
	self.screen = screen.x
	local wide = screen.x >= 1240
	local width = wide and 1152 or 656
	local columns = wide and 6 or 3
	for _, name in ipairs({ "Kinds", "Rest" }) do
		find(name):set("UiElement", { size = vec(width, 0) })
	end
	for name in pairs(KINDS) do
		find(name):set("UiElement", { size = vec((width - 10 * (columns - 1)) / columns, 76) })
	end
	for index = 1, #COLORS do
		find("Color " .. index):set("UiElement", { size = vec(wide and 56 or 73, 56) })
	end
	find("Drive"):set("UiElement", { size = vec(wide and 176 or 212, 62) })
	self.covered = (wide and 212 or 378) / screen.y
end

function Garage:update(dt)
	self:arrange()
	if not self.choosing then
		if input.key_pressed(self.key) or input.pad_pressed("x") then
			self:open(true)
		end
		self:show_driver()
		return
	end
	self.fresh = self.fresh - 1
	if self.fresh == 0 then
		ui.focus(find("Drive"))
	end
	-- The panel covers the lower part of the picture, so the car is above the middle.
	local covered = self.covered
	local place, size = self.player.position, KINDS[self.kind].size
	if self.two_d then
		self.camera.position = vec(place.x, place.y - self.lens.height * covered * 0.5, self.camera.position.z)
		return
	end
	-- Goes around the car, or where a finger or the mouse drags it.
	local dragged = input.dragged().x
	if input.mouse("left") and not ui.hovered() then
		dragged = dragged + input.mouse_moved().x
	end
	self.angle = self.angle + dt * 14 - dragged * 0.4
	local turn, away = math.rad(self.angle), (2.4 + size.z * 0.55) / (1 - covered)
	if ui.size().x < ui.size().y then
		away = away * 1.55
	end
	self.camera.position = place + vec(math.sin(turn) * away, 1.1 + size.y * 0.5, math.cos(turn) * away)
	self.camera:look_at(place - vec(0, away * covered * 0.5, 0))
end

-- Karts are open. Through the driver's eyes, the driver would be in the way.
function Garage:show_driver()
	local seat = self.camera:script("seat")
	self.driver.active = KINDS[self.kind].open == true and (self.choosing or not (seat and seat.active))
end

function Garage:on_toggle(button, on)
	if not on then
		return
	end
	if KINDS[button.name] then
		self.kind = button.name
	else
		self.color = tonumber(button.name:match("%d+"))
	end
	self:build()
	self:show_driver()
end

function Garage:on_click(button)
	if button.name == "Drive" then
		self:open(false)
	elseif button.name == "Change car" then
		self:open(true)
	end
end

return Garage
