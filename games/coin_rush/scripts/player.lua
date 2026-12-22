local Game = require("game")

local Player = {
	speed = 6, -- meters per second
	jump = 8,
	deepest = -0.4, -- in water, below this it cannot stand any more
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
	local want = vec()
	local up = entity.velocity.y
	if Game.playing then
		want = input.direction() * self.speed
		if entity.grounded and (input.key_pressed("space") or input.pad_pressed("a")) then
			up = self.jump
			audio.play("jump", { variation = 0.1 })
		end
	end
	entity.velocity = vec(want.x, up, -want.y)

	-- A puff where it lands.
	local feet = entity.position - vec(0, 0.95, 0)
	if entity.grounded and self.falling and self.falling < -4 and feet.y > -0.3 then
		particles.play("dust", feet, { scale = 0.6 })
	end
	self.falling = entity.velocity.y

	if entity.position.y < self.deepest then
		self:hurt("splash")
	end
end

-- Called by the chaser too. Back to the start, but the coins stay collected.
function Player:hurt(effect)
	particles.play(effect, self.entity.position, { scale = effect == "explosion" and 0.6 or 1 })
	audio.play("explosion")
	self.entity:teleport(self.home)
end

return Player
