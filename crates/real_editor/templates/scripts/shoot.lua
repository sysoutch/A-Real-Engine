local Aim = require("aim")
local Controls = require("controls")

-- Shoots where the player points. Hold the left mouse button or the right
-- trigger.
local Shoot = {
	bullet = "prefabs/bullet.prefab.ron",
	speed = 30, -- meters per second
	pause = 0.2, -- seconds between two shots
	range = 60, -- meters
}

function Shoot:start()
	self.next_shot = 0
end

function Shoot:update()
	if not Controls.fire() or time.now() < self.next_shot then
		return
	end
	self.next_shot = time.now() + self.pause

	local from = self.entity.position + vec(0, 0.4, 0)
	local way
	if Aim.looks() then
		-- At what is in the middle of the screen, which is not straight ahead
		-- of the player when the camera stands behind them.
		local ray = Aim.ray()
		local hit = physics.raycast(ray.origin, ray.direction, self.range, self.entity)
		local target = hit and hit.point or ray.origin + ray.direction * self.range
		way = target - from
	else
		way = Aim.on_ground(from.y) - from
		way.y = 0
	end
	way = way:normalized()
	-- Starts in front of the player, so that it does not hit them.
	local bullet = spawn(self.bullet, from + way)
	bullet.velocity = way * self.speed
	audio.play("hit", { volume = 0.5, variation = 0.2 })
end

return Shoot
