-- Tells the shader of the shield where it was hit, and how long ago. If nobody
-- shoots at it for a while, it is hit somewhere by itself.
local Shield = {
	wait = 2.6, -- seconds
}

function Shield:start()
	self.age = self.wait - 0.5
end

-- Called by game.lua with a place in the world.
function Shield:struck(place)
	local off = place - self.entity.position
	self.entity:set_shader("hit", { off.x, off.y, off.z })
	self.age = 0
end

function Shield:update(dt)
	self.age = self.age + dt
	if self.age > self.wait then
		local side = vec(math.random() * 1.4 - 0.7, math.random() * 1.2 - 0.4, 1)
		self:struck(self.entity.position + side)
	end
	self.entity:set_shader("age", self.age)
end

return Shield
