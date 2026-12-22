-- Flies until it touches something. Objects with the right name are removed.
local Bullet = {
	hits = "Target",
	life = 2, -- seconds
}

function Bullet:start()
	self:after(self.life, function()
		self.entity:destroy()
	end)
end

function Bullet:on_touch(other)
	if other.name == "Player" or other.name == self.entity.name then
		return
	end
	if other.name == self.hits then
		particles.play("explosion", other.world_position, { scale = 0.5 })
		audio.play("explosion", { variation = 0.2 })
		other:destroy()
	end
	self.entity:destroy()
end

return Bullet
