local Game = require("game")

-- Belongs to the object that everything on the screen is inside of.
local Interface = {}

function Interface:on_click(button)
	if button.name == "Start again" then
		Game.refill = true
	end
end

function Interface:update()
	local gems = find_all("Gem")
	local count = Game.count()
	find("Count").text = count .. " of " .. #gems .. " crystals"

	local player = find("Player").position
	local nearest, place = 1000, nil
	for _, gem in ipairs(gems) do
		local far = gem.position:distance(player)
		if gem.position.y > -100 and far < nearest then
			nearest, place = far, gem.position
		end
	end
	local text = "Dig on as you like"
	if place then
		-- To the left or right of where the player looks.
		local camera = find("Camera")
		local way = place - camera.world_position
		local ahead, side = way:dot(camera.forward), way:dot(camera.right)
		local where = "ahead"
		if ahead < 0 and math.abs(side) < -ahead then
			where = "behind you"
		elseif math.abs(side) > math.abs(ahead) * 0.35 then
			where = side > 0 and "to the right" or "to the left"
		end
		text = "Nearest: " .. math.floor(nearest + 0.5) .. " m, " .. where
	end
	find("Nearest").text = text

	local won = count == #gems
	if won ~= self.won then
		self.won = won
		find("Won").visible = won
		if won then
			self:task(function()
				for _ = 1, 5 do
					particles.play("confetti", player + vec(math.random(-3, 3), 1.5, math.random(-3, 3)))
					wait(0.35)
				end
				wait(6)
				find("Won").visible = false
			end)
		end
	end
end

return Interface
