-- Where the player points: at the middle of the screen while the mouse turns
-- the camera, and at the mouse otherwise.
local Aim = {}

-- Camera scripts that turn with the mouse.
local LOOKING = { "first_person", "orbit" }

function Aim.looks()
	local camera = find("Camera")
	for _, name in ipairs(LOOKING) do
		local view = camera and camera:script(name)
		if view and view.active then
			return true
		end
	end
	return false
end

-- A table with `origin` and `direction`.
function Aim.ray()
	if Aim.looks() then
		local camera = find("Camera")
		return { origin = camera.world_position, direction = camera.forward }
	end
	return camera.ray()
end

-- The place on the ground that the player points at. `height` is how high the
-- ground is.
function Aim.on_ground(height)
	local ray = Aim.ray()
	if math.abs(ray.direction.y) < 0.001 then
		return ray.origin + ray.direction * 100
	end
	local distance = (height - ray.origin.y) / ray.direction.y
	return ray.origin + ray.direction * distance
end

return Aim
