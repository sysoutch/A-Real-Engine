local Game = require("game")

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
	if not Game.started then
		-- Behind the first menu, it flies around the island.
		local angle = math.sin(time.now() * 0.12) * 0.9
		entity.position = vec(math.sin(angle) * 17, 8.5, math.cos(angle) * 17)
		entity:look_at(vec(0, -1, 0))
		return
	end
	local part = 1 - math.exp(-dt / self.softness)
	entity.position = entity.position:lerp(player.position + self.offset, part)
	entity:look_at(player.position)
end

-- All coins are collected: a party, then the menu.
function Camera:celebrate()
	self:task(function()
		local middle = find("Player").position
		for _ = 1, 6 do
			local place = middle + vec(math.random(-5, 5), math.random(-1, 1), math.random(-6, 1))
			particles.play("confetti", place)
			audio.play("coin", { pitch = 0.8, variation = 0.3 })
			wait(0.35)
		end
		find("Interface"):script("interface"):win()
	end)
end

return Camera
