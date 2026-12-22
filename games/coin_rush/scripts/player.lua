local Player = {
	speed = 6, -- meters per second
	jump = 8,
}

function Player:start()
	self.home = self.entity.position
end

-- Movement belongs here, because it runs in step with the physics.
function Player:fixed_update()
	local entity = self.entity
	local want = input.direction() * self.speed
	local up = entity.velocity.y
	if entity.grounded and (input.key_pressed("space") or input.pad_pressed("a")) then
		up = self.jump
		audio.play("jump", { variation = 0.1 })
	end
	entity.velocity = vec(want.x, up, -want.y)

	if entity.position.y < -8 then
		self:hurt()
	end
end

function Player:update()
	if input.key_pressed("escape") then
		quit()
	end
end

-- Called by the chaser.
function Player:hurt()
	particles.play("explosion", self.entity.position, { scale = 0.6 })
	audio.play("explosion")
	self.entity:teleport(self.home)
end

return Player
