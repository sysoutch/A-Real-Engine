local Controls = require("controls")

-- Walks, jumps and swims. Needs a CharacterController.
local Walk = {
	speed = 5.5, -- meters per second
	jump = 7.5,
	swim = 3.2,
}

function Walk:start()
	self.home = self.entity.position
end

-- A key press lasts one frame, so it is remembered for the next physics step.
function Walk:update()
	if Controls.jump() then
		self.jump_asked = true
	end
end

function Walk:back_home()
	self.entity:teleport(self.home)
end

-- Movement belongs here, because it runs in step with the physics.
function Walk:fixed_update(dt)
	local entity = self.entity
	local camera = find("Camera")
	local forward, right = camera.forward, camera.right
	forward.y, right.y = 0, 0
	local want = Controls.move()
	local way = right:normalized() * want.x + forward:normalized() * want.y

	-- How far the middle of the player is under water.
	local place = entity.position
	local surface = water.height(place)
	local under = surface and surface - place.y or -10
	local up, speed = entity.velocity.y, self.speed
	if under > 0.1 then
		speed = self.swim
		-- Floats with the eyes above the water. The last part holds against gravity.
		local rise = math.max(-1.2, math.min(2.4, (under - 0.3) * 3)) + 1.65
		if Controls.rise() then
			-- Near the surface with a jump, to get out onto a bank.
			rise = under < 0.7 and 6 or 4.5
		end
		up = up + (rise - up) * (1 - math.exp(-dt * 6))
	elseif self.jump_asked and entity.grounded then
		up = self.jump
		audio.play("jump", { variation = 0.1 })
	end
	self.jump_asked = false
	if under > 0.1 and not self.wet and entity.velocity.y < -3 then
		particles.play("splash", vec(place.x, surface, place.z))
	end
	self.wet = under > 0.1
	entity.velocity = vec(way.x * speed, up, way.z * speed)

	-- Fell off the world: back to the start.
	if place.y < -12 then
		self:back_home()
	end
end

return Walk
