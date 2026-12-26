-- Follows the player from a fixed angle: from the side, from above, or from a
-- corner. The offset decides which.
local Follow = {
	active = true, -- switch_view.lua turns this on and off
	target = "Player",
	offset = vec(0, 18, 3), -- from the player to the camera
	softness = 0.15, -- seconds to catch up
	height = 0, -- looks at a place this far above the middle of the player
}

function Follow:update(dt)
	local player = find(self.target)
	if not self.active or not player then
		return
	end
	local entity = self.entity
	local part = 1 - math.exp(-dt / self.softness)
	entity.position = entity.position:lerp(player.position + self.offset + vec(0, self.height, 0), part)
	-- Always the same angle, also while it catches up.
	entity:look_at(entity.position - self.offset)
end

return Follow
