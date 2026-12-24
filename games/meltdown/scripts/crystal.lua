local Game = require("game")

-- A crystal inside of rock. Once nothing is left between it and the player, it
-- can be taken.
local Crystal = {
	number = 1,
	near = 3.6, -- from how far the player takes it
}

function Crystal:start()
	self.home = self.entity.position
end

function Crystal:update(dt)
	local entity = self.entity
	entity:turn(vec(0, 30 * dt, 0))
	local found = Game.found[self.number] == true
	if found then
		-- Far below the world while it is gone, so that it can come back.
		entity.position = self.home - vec(0, 300, 0)
		return
	end
	entity.position = self.home
	local eye = find("Camera").world_position
	local way = self.home - eye
	local far = way:length()
	if far < self.near and not melt.ray(eye, way, far) then
		Game.found[self.number] = true
		particles.play("magic", self.home, { scale = 0.7 })
		particles.play("glitter", self.home)
		audio.play("coin", { pitch = 0.9, variation = 0.05 })
	end
end

return Crystal
