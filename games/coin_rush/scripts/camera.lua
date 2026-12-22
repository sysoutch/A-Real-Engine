local Camera = {
	offset = vec(0, 8, 9),
	softness = 0.15, -- seconds to catch up
}

function Camera:update(dt)
	local player = find("Player")
	if not player then
		return
	end
	local entity = self.entity
	local part = 1 - math.exp(-dt / self.softness)
	entity.position = entity.position:lerp(player.position + self.offset, part)
	entity:look_at(player.position)
end

-- All coins are collected: fireworks, then the menu.
function Camera:celebrate()
	self:task(function()
		for _ = 1, 6 do
			local place = vec(math.random(-6, 6), math.random(3, 6), math.random(-6, 2))
			particles.play("explosion", place)
			audio.play("explosion", { position = place, variation = 0.3 })
			wait(0.4)
		end
		find("Interface"):script("interface"):win()
	end)
end

return Camera
