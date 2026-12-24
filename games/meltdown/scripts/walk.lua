local Controls = require("controls")

-- Walks and jumps. Needs a CharacterController.
local Walk = {
	speed = 5, -- meters per second
	jump = 6.5,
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

function Walk:fixed_update()
	local entity, camera = self.entity, find("Camera")
	local forward, right = camera.forward, camera.right
	forward.y, right.y = 0, 0
	local want = Controls.move()
	local way = right:normalized() * want.x + forward:normalized() * want.y
	local up = entity.velocity.y
	if self.jump_asked and entity.grounded then
		up = self.jump
		audio.play("jump", { variation = 0.1, volume = 0.5 })
	end
	self.jump_asked = false
	entity.velocity = vec(way.x * self.speed, up, way.z * self.speed)
	if entity.position.y < -12 then
		entity:teleport(self.home)
	end
end

return Walk
