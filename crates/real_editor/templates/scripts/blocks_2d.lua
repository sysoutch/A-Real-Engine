-- Builds with blocks on a grid. The left mouse button or a finger puts a block
-- at that place, the right mouse button takes a block away.
local Blocks = {
	block = "prefabs/block.prefab.ron",
}

function Blocks:update()
	local put = input.mouse_pressed("left") and not ui.hovered()
	local take = input.mouse_pressed("right")
	if not put and not take then
		return
	end
	local mouse = camera.mouse()
	local place = vec(math.floor(mouse.x + 0.5), math.floor(mouse.y + 0.5), 0)
	local there = physics.at(place)
	if take then
		for _, object in ipairs(there) do
			if object.name == "Block" then
				audio.play("hit", { variation = 0.2 })
				object:destroy()
			end
		end
	elseif #there == 0 then
		spawn(self.block, place)
		audio.play("click")
	end
end

return Blocks
