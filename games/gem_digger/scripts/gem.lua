local Game = require("game")

-- A crystal inside of the rock. Its light shines through the wall a little, and
-- the wall glitters now and then.
local Gem = {
	number = 1,
	wall = vec(), -- where the wall in front of it is
	near = 3.4, -- from how far the player takes it
}

function Gem:start()
	self.wait = math.random() * 2
	self.home = self.entity.position
	self.away = false
end

function Gem:update(dt)
	local entity = self.entity
	local found = Game.found[self.number] == true
	if found ~= self.away then
		-- Far below the world while it is gone, so that it can come back.
		self.away = found
		entity.position = found and self.home - vec(0, 300, 0) or self.home
	end
	local player = find("Player")
	if found or not player then
		return
	end
	local far = player.position:distance(self.home)
	if far < self.near and not terrain.is_solid(self.home) then
		particles.play("magic", self.home, { scale = 0.8 })
		particles.play("glitter", self.home)
		audio.play("coin", { pitch = 0.9, variation = 0.05 })
		Game.collect(self.number)
		return
	end
	entity:turn(vec(0, 20 * dt, 0))
	self.wait = self.wait - dt
	if self.wait < 0 and far < 22 then
		self.wait = 1.6 + math.random()
		if terrain.is_solid(self.home) then
			particles.play("glitter", self.wall, { scale = 0.45 })
		end
	end
end

return Gem
