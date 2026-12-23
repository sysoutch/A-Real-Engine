local Game = require("game")

-- Fire comes out of it again and again, and smoke a moment before.
local Vent = {
	rest = 2.4, -- seconds without anything
	smoke = 0.9,
	fire = 1.5,
	height = 2.6, -- how far up the fire hurts
	ahead = 0, -- seconds that it is ahead of others
}

function Vent:start()
	self.flame = self.entity.children[2]
	self.cloud = self.entity.children[3]
	self.glow = self.entity.children[4]
	self.clock = self.ahead
	self.state = "rest"
end

function Vent:change(state)
	self.state = state
	self.cloud:emit(state == "smoke")
	self.flame:emit(state == "fire")
	if state == "fire" then
		audio.play("explosion", { pitch = 1.6, volume = 0.35, position = self.entity.position })
	end
end

function Vent:fixed_update(dt)
	self.clock = self.clock + dt
	local at = self.clock % (self.rest + self.smoke + self.fire)
	local state = at < self.rest and "rest" or at < self.rest + self.smoke and "smoke" or "fire"
	if state ~= self.state then
		self:change(state)
	end
	self.bright = (self.bright or 0) + ((state == "fire" and 1 or 0) - (self.bright or 0)) * math.min(dt * 8, 1)
	self.glow:set("PointLight", { intensity = self.bright * 22 })

	-- The flames need a moment to rise.
	local player = find("Player")
	if state == "fire" and at > self.rest + self.smoke + 0.15 and player and Game.playing then
		local way = player.position - self.entity.position
		local near = vec(way.x, 0, way.z):length() < 1.15
		if near and way.y > 0 and way.y - 1 < self.height then
			player:script("player"):hurt("explosion")
		end
	end
end

return Vent
