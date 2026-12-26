local Controls = require("controls")

-- Walks and jumps in a 3D world. Needs a CharacterController. With Swimming and
-- Climbing on the same object, the velocity moves it in water and up walls too.
local Walk = {
	speed = 6, -- meters per second
	jump = 8,
	side_only = false, -- for games seen from the side: only left and right
}

function Walk:start()
	self.home = self.entity.position
	self.body = self.entity.children[1]
end

-- Forward and right as the camera sees them, flat on the ground.
local function camera_axes()
	local camera = find("Camera")
	if not camera then
		return vec(0, 0, -1), vec(1, 0, 0)
	end
	local forward, right = camera.forward, camera.right
	-- A camera that looks straight down has no forward: use the top of the picture.
	if math.abs(forward.y) > 0.95 then
		forward = camera.up
	end
	forward.y, right.y = 0, 0
	return forward:normalized(), right:normalized()
end

-- A key press lasts one frame, so it is remembered for the next physics step.
function Walk:update()
	if Controls.jump() then
		self.jump_asked = true
	end
end

-- Movement belongs here, because it runs in step with the physics.
function Walk:fixed_update()
	local entity = self.entity
	local want = Controls.move()
	local way
	if self.side_only then
		way = vec(want.x, 0, 0)
	else
		local forward, right = camera_axes()
		way = right * want.x + forward * want.y
	end

	local up = entity.velocity.y
	-- A jump also lets go of a wall and leaps out of the water.
	if self.jump_asked and (entity.grounded or entity.climbing or entity.swimming) then
		up = self.jump
		audio.play("jump", { variation = 0.1 })
	end
	self.jump_asked = false
	if entity.swimming and Controls.dive() then
		up = -self.speed * 0.5
	end
	entity.velocity = vec(way.x * self.speed, up, way.z * self.speed)

	if way:length() > 0.1 then
		self.body:look_at(entity.position + way)
	end
	-- Fell off the world: back to the start.
	if entity.position.y < -10 then
		entity:teleport(self.home)
	end
end

return Walk
