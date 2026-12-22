local Player = {
	speed = 6, -- meters per second
	jump = 8,
}

function Player:start()
	self.home = self.entity.position
	self.hero = self.entity.children[1]
	self.facing = vec(0, 0, 1)
end

-- The hero turns to where the player runs. Which animation it shows is decided
-- by its AnimationStates.
function Player:update(dt)
	local move = self.entity.velocity
	local way = vec(move.x, 0, move.z)
	if way:length() > 0.3 then
		self.facing = self.facing:lerp(way:normalized(), math.min(dt * 12, 1))
	end
	if self.facing:length() > 0.05 then
		local feet = self.entity.position - vec(0, 1, 0)
		-- Models look towards us, but look_at turns the back side to us.
		self.hero:look_at(feet - self.facing)
	end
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

-- Called by the chaser.
function Player:hurt()
	particles.play("explosion", self.entity.position, { scale = 0.6 })
	audio.play("explosion")
	self.entity:teleport(self.home)
end

return Player
