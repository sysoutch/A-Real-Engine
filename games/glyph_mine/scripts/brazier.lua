local Game = require("game")

-- A bowl that starts to burn when the hero touches it. Shades stay away from
-- its light.
local Brazier = {
	lit = false,
	bright = 1.5,
}

function Brazier:start()
	for _, part in ipairs(self.entity.children) do
		self[part.name:lower()] = part
	end
	self.time = math.random() * 50
	self.glow = 0
	if self.lit then
		self.glow = 1
		self:burn()
	end
end

function Brazier:burn()
	self.lit = true
	self.flame:script("spray").burning = true
	local place = self.entity.position
	table.insert(Game.fires, { place = vec(place.x, place.y), radius = Game.firelight })
end

function Brazier:update(dt)
	self.time = self.time + dt
	if self.lit then
		self.glow = math.min(self.glow + dt * 2.5, 1)
		local t = self.time
		local wave = math.sin(t * 8.3) * 0.5 + math.sin(t * 12.1 + 2) * 0.3 + math.sin(t * 2.9) * 0.4
		self.light:set("Light2d", { intensity = self.bright * self.glow * (1 + wave * 0.1) })
		return
	end
	local hero = Game.hero()
	local place = self.entity.position
	if hero and Game.runs() and hero.position:distance(vec(place.x, place.y + 0.4)) < 1.35 then
		self:burn()
		audio.play("light")
		spawn("burst_fire", place + vec(0, 1.6, 1))
	end
end

return Brazier
