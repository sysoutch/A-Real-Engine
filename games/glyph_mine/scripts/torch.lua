-- Lets the light of a torch flicker.
local Torch = {
	bright = 1.7,
	flicker = 0.13,
}

function Torch:start()
	for _, part in ipairs(self.entity.children) do
		if part.name == "Light" then
			self.light = part
		end
	end
	self.time = math.random() * 50
end

function Torch:update(dt)
	self.time = self.time + dt
	local t = self.time
	local wave = math.sin(t * 9.1) * 0.5 + math.sin(t * 13.7 + 1) * 0.3 + math.sin(t * 3.3) * 0.4
	self.light:set("Light2d", { intensity = self.bright * (1 + wave * self.flicker) })
end

return Torch
