-- A key that turns and floats until someone takes it. A door from the library
-- opens as soon as its key is gone.
local Key = {
	who = "Player", -- who may take it
	turn = 90, -- degrees per second
}

function Key:start()
	self.home = self.entity.position
	self.clock = 0
end

function Key:update(dt)
	self.clock = self.clock + dt
	self.entity:turn(vec(0, self.turn * dt, 0))
	self.entity.position = self.home + vec(0, math.sin(self.clock * 2) * 0.08, 0)
end

function Key:on_touch(other)
	if self.taken or other.name ~= self.who then
		return
	end
	self.taken = true
	audio.play("library/key/taken.wav")
	particles.play("glitter", self.entity.world_position)
	self.entity:destroy()
end

return Key
