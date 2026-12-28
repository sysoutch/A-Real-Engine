-- Changes how the race is drawn: with models, or with sprites that have pictures from all
-- around. Everything drives the same way, only what is seen differs. Belongs to the
-- object "Looks", whose buttons are named like the looks.
local Looks = {
	look = "Smooth",
}

-- `hard` changes from side to side at once, and `steps` is in how many steps things get
-- twice as large when they come closer. Both are what sprites in old games did.
local LOOKS = {
	{ name = "3D" },
	{ name = "Smooth", fake = true, style = "stylized", steps = 0 },
	{ name = "Old games", fake = true, style = "pixel art", hard = true, steps = 6 },
}

-- Of the button that is chosen and of the others.
local ON, INK = { 1, 0.62, 0.12, 1 }, { 0.05, 0.02, 0, 1 }
local OFF, PALE = { 1, 1, 1, 0.08 }, { 1, 1, 1, 1 }

function Looks:start()
	self:show()
end

function Looks:update()
	if not actions.pressed("Change look") then
		return
	end
	for index, look in ipairs(LOOKS) do
		if look.name == self.look then
			self.look = LOOKS[index % #LOOKS + 1].name
			break
		end
	end
	self:show()
end

function Looks:on_toggle(button, on)
	if on then
		self.look = button.name
		self:show()
	end
end

function Looks:show()
	for _, look in ipairs(LOOKS) do
		local chosen = look.name == self.look
		local button = find(look.name)
		button.on = chosen
		button:set("UiPanel", { color = chosen and ON or OFF })
		button:set("UiText", { color = chosen and INK or PALE })
		button:set("UiIcon", { color = chosen and INK or PALE })
		if chosen then
			style.set(look.style or "stylized")
			style.set_fake_3d(look.fake == true)
			if look.fake then
				for _, thing in ipairs(find_with("Fake3d")) do
					thing:set("Fake3d", { hard_turns = look.hard == true, size_steps = look.steps })
				end
			end
		end
	end
end

return Looks
