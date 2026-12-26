local Controls = require("controls")

-- Belongs to the object that everything on the screen is inside of. Every coin
-- shows the world in the next look, so whoever finds them all has seen each one.
local Interface = {
	turns = true, -- coins change the look
}

function Interface:start()
	audio.music("music", { fade = 2 })
	self.coins = #find_all("Coin")
	self.time = 0
	self.turn = 0
end

function Interface:update(dt)
	local left, player = #find_all("Coin"), find("Player")
	if left < self.coins then
		self.turn = self.turn + self.coins - left
		self.coins = left
	end
	-- Not in the middle of a jump: another camera would lead it astray.
	if self.turns and self.turn > 0 and player.grounded and not Controls.paused then
		self.turn = self.turn - 1
		find("Choices"):script("hybrid"):next_look()
		particles.play("magic", player.position)
	end
	if left > 0 then
		self.time = self.time + dt
	elseif not self.won then
		self.won = true
		self:celebrate()
	end
end

function Interface:celebrate()
	find("Coins").visible = false
	find("Won").visible = true
	find("Won text").text = string.format("All coins in %d:%02d", self.time // 60, math.floor(self.time % 60))
	self:task(function()
		for _ = 1, 6 do
			local place = find("Player").position
			particles.play("confetti", place + vec(math.random(-3, 3), 1.8, math.random(-1, 1)))
			wait(0.35)
		end
	end)
end

return Interface
