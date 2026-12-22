-- Something the player collects by touching it.
local Pickup = {
	turn_speed = 120, -- degrees per second
	sound = "coin",
}

function Pickup:update(dt)
	self.entity:turn(vec(0, self.turn_speed * dt, 0))
end

function Pickup:on_touch(other)
	if self.taken or other.name ~= "Player" then
		return
	end
	self.taken = true
	audio.play(self.sound, { variation = 0.05 })
	particles.play("glitter", self.entity.world_position)
	self.entity:destroy()
end

return Pickup
