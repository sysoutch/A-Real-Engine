local Game = require("game")

-- Belongs to the object that everything on the screen is inside of.
local Interface = {}

local SLOTS = { "Heat beam slot", "Laser slot", "Plasma slot", "Thermite slot" }
local COLORS = {
	vec(0.4, 0.7, 1),
	vec(1, 0.28, 0.22),
	vec(0.62, 0.45, 1),
	vec(1, 0.6, 0.2),
}

function Interface:start()
	Game.found = {}
end

function Interface:weapon()
	return find("Weapon"):script("weapon")
end

function Interface:on_click(button)
	if button.name == "Start again" then
		self:again()
	end
	for number, name in ipairs(SLOTS) do
		if button.name == name then
			self:weapon():choose(number)
		end
	end
end

function Interface:again()
	Game.start_again()
	local player = find("Player")
	player:teleport(player:script("walk").home)
end

function Interface:update()
	if input.key_pressed("r") then
		self:again()
	end
	local fingers = input.touch()
	find("Help").visible = not fingers

	-- On a screen that is higher than wide the slots go above the stick.
	local screen = ui.size()
	local high = fingers and screen.y > screen.x and -270 or -24
	if high ~= self.high then
		self.high = high
		find("Weapons"):set("UiElement", { position = vec(0, high) })
	end

	local weapon = self:weapon()
	if weapon.number ~= self.shown or fingers ~= self.fingers then
		self.shown, self.fingers = weapon.number, fingers
		for number, name in ipairs(SLOTS) do
			local color, chosen = COLORS[number], number == weapon.number
			local slot = find(name)
			slot:set("UiPanel", { border = chosen and 3 or 0, border_color = { color.x, color.y, color.z, 1 } })
			slot:set("UiElement", { opacity = chosen and 1 or 0.6 })
			-- The number is a key, which fingers do not have.
			slot.children[1].visible = not fingers
		end
		find("Weapon name").text = weapon:name()
	end

	local count = Game.count()
	if count ~= self.count then
		self.count = count
		find("Count").text = count .. " of " .. Game.all .. " crystals"
		find("Won").visible = count == Game.all
		if count == Game.all then
			audio.play("coin", { pitch = 0.6 })
		end
	end
end

return Interface
