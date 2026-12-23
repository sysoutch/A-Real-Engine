local Game = require("game")

local Camera = {
	offset = vec(0, 8, 9),
	softness = 0.15, -- seconds to catch up
	orbit = 17, -- behind the menu: how far from the middle of the level it flies
	height = 8.5,
}

function Camera:start()
	-- The interface is in the first scene, and stays. If the editor starts
	-- another one, that scene is fetched first and comes back here.
	if not find("Interface") then
		Game.wanted = Game.find_level()
		scene.load(Game.levels[1].scene)
	end
end

-- A picture that is higher than wide shows less to the sides, so the camera
-- goes further away.
function Camera:pull()
	local size = ui.size()
	return math.max(1, math.min(1.25 * size.y / size.x, 1.7))
end

function Camera:update(dt)
	local player = find("Player")
	if not player then
		return
	end
	local entity = self.entity
	if not Game.started then
		-- Behind the first menu, it flies around the level.
		local angle = math.sin(time.now() * 0.12) * 0.9
		local far = self.orbit * self:pull()
		entity.position = vec(math.sin(angle) * far, self.height * self:pull(), math.cos(angle) * far)
		entity:look_at(vec(0, -1, 0))
		self.flying = true
		return
	end
	local goal = player.position + self.offset * self:pull()
	-- Into a level it jumps, and from the menu it glides.
	if not self.placed and not self.flying then
		entity.position = goal
	end
	self.placed = true
	local part = 1 - math.exp(-dt / self.softness)
	entity.position = entity.position:lerp(goal, part)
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
