local Controls = require("controls")

-- Shoots at the mouse, or at the place a finger touches.
local Shoot = {
	bullet = "prefabs/bullet.prefab.ron",
	speed = 18, -- meters per second
	pause = 0.2, -- seconds between two shots
}

function Shoot:start()
	self.next_shot = 0
end

function Shoot:update()
	if not Controls.fire() or time.now() < self.next_shot then
		return
	end
	self.next_shot = time.now() + self.pause

	local from = self.entity.position
	local way = camera.mouse() - from
	way.z = 0
	way = way:normalized()
	-- Starts beside the player, so that it does not hit them.
	local bullet = spawn(self.bullet, from + way)
	bullet.velocity = way * self.speed
	audio.play("hit", { volume = 0.5, variation = 0.2 })
end

return Shoot
