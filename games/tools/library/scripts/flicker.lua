-- Lets a light flicker like a fire.
local Flicker = {
	strength = 0.25, -- how much, from 0 to 1
	speed = 9,
}

function Flicker:start()
	self.usual = self.entity:get("PointLight").intensity
	self.clock = math.random() * 100
end

function Flicker:update(dt)
	self.clock = self.clock + dt * self.speed
	local at = self.clock
	local wave = (math.sin(at) + math.sin(at * 1.7) + math.sin(at * 2.9)) / 3
	self.entity:set("PointLight", { intensity = self.usual * (1 + wave * self.strength) })
end

return Flicker
