-- Lets a floor with a picture drift. After one length of the picture it starts
-- over, which nobody can see.
local Flow = {
	speed = vec(0.25, 0, 0.12), -- meters per second
	picture = 20, -- how many meters the picture covers
}

function Flow:start()
	self.home = self.entity.position
	self.moved = vec()
end

function Flow:update(dt)
	local moved = self.moved + self.speed * dt
	self.moved = vec(moved.x % self.picture, 0, moved.z % self.picture)
	self.entity.position = self.home + self.moved
end

return Flow
