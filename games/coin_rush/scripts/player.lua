local Game = require("game")

local Player = {
	speed = 6, -- meters per second
	jump = 8,
	deepest = -0.4, -- in water, below this it cannot stand any more
	lands = "splash", -- the effect when it falls into what is around the level
	slide = 2.6, -- on ice: how fast it changes its direction
}

function Player:start()
	self.home = self.entity.position
	self.hero = self.entity.children[1]
	self.facing = vec(0, 0, 1)
	self.on_ice = false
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
		self.hero:look_at(feet + self.facing)
	end
end

-- Movement belongs here, because it runs in step with the physics.
function Player:fixed_update(dt)
	local entity = self.entity
	local want = vec()
	local up = entity.velocity.y
	if Game.playing then
		want = (input.direction() + Game.steer):limited(1) * self.speed
		if entity.grounded and (input.key_pressed("space") or input.pad_pressed("a") or Game.jump) then
			up = self.jump
			Game.jump = false
			audio.play("jump", { variation = 0.1 })
		end
	end
	if entity.grounded then
		local below = physics.raycast(entity.position, vec(0, -1, 0), 1.5, entity)
		self.on_ice = below ~= nil and below.object.name == "Ice"
	end
	local velocity = vec(want.x, up, -want.y)
	if self.on_ice then
		local now = entity.velocity
		local part = 1 - math.exp(-dt * self.slide)
		velocity.x = now.x + (velocity.x - now.x) * part
		velocity.z = now.z + (velocity.z - now.z) * part
	end
	entity.velocity = velocity

	-- A puff where it lands.
	local feet = entity.position - vec(0, 0.95, 0)
	if entity.grounded and self.falling and self.falling < -4 and feet.y > -0.3 then
		particles.play("dust", feet, { scale = 0.6 })
	end
	self.falling = entity.velocity.y

	if entity.position.y < self.deepest then
		self:hurt(self.lands)
	end
end

-- Called by everything that is dangerous. Back to the start, but the coins stay
-- collected.
function Player:hurt(effect)
	particles.play(effect, self.entity.position, { scale = effect == "explosion" and 0.6 or 1 })
	audio.play("explosion")
	self.on_ice = false
	self.entity:teleport(self.home)
end

return Player
