-- Keeps the player in the picture of a 2D game.
local Camera = {
	active = true, -- other scripts can turn this off
	target = "Player",
	softness = 0.15, -- seconds to catch up
}

function Camera:update(dt)
	local player = find(self.target)
	if not self.active or not player then
		return
	end
	local entity = self.entity
	local goal = player.position
	goal.z = entity.position.z
	entity.position = entity.position:lerp(goal, 1 - math.exp(-dt / self.softness))
end

return Camera
