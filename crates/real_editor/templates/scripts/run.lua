local Controls = require("controls")

-- Runs and jumps in a 2D world seen from the side. Needs a CharacterController.
local Run = {
	speed = 7, -- meters per second
	jump = 11,
}

function Run:start()
	self.home = self.entity.position
end

-- A key press lasts one frame, so it is remembered for the next physics step.
function Run:update()
	if Controls.jump() then
		self.jump_asked = true
	end
end

-- Movement belongs here, because it runs in step with the physics.
function Run:fixed_update()
	local entity = self.entity
	local up = entity.velocity.y
	if self.jump_asked and entity.grounded then
		up = self.jump
		audio.play("jump", { variation = 0.1 })
	end
	self.jump_asked = false
	entity.velocity = vec(Controls.move().x * self.speed, up, 0)

	-- Fell off the world: back to the start.
	if entity.position.y < -12 then
		entity:teleport(self.home)
	end
end

return Run
