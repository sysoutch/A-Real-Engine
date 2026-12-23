local Aim = require("aim")
local Controls = require("controls")

-- Builds with blocks on a grid of one meter. The left mouse button puts a
-- block where the player points, the right one takes a block away.
local Blocks = {
	block = "prefabs/block.prefab.ron",
	reach = 8, -- meters from the player, while the mouse turns the camera
}

-- The middle of the grid cell that a place is in.
local function cell(place)
	return vec(math.floor(place.x + 0.5), math.floor(place.y) + 0.5, math.floor(place.z + 0.5))
end

function Blocks:update()
	local put, take = Controls.build()
	if not put and not take then
		return
	end
	local ray = Aim.ray()
	local hit = physics.raycast(ray.origin, ray.direction, 200, self.entity)
	if not hit then
		return
	end
	-- The camera may stand behind the player, so it is not what counts.
	if Aim.looks() and hit.point:distance(self.entity.position) > self.reach then
		return
	end
	if take then
		if hit.object.name == "Block" then
			audio.play("hit", { variation = 0.2 })
			hit.object:destroy()
		end
		return
	end
	-- Half a block away from the surface is inside the free cell next to it.
	local place = cell(hit.point + hit.normal * 0.5)
	-- Not where the player stands.
	local feet = self.entity.position
	if math.abs(place.x - feet.x) < 1 and math.abs(place.z - feet.z) < 1 and math.abs(place.y - feet.y) < 1.5 then
		return
	end
	spawn(self.block, place)
	audio.play("click")
end

return Blocks
