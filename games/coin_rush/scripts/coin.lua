local Game = require("game")

local Coin = {
	turn_speed = 120, -- degrees per second
}

function Coin:start()
	Game.coins_left = Game.coins_left + 1
end

function Coin:update(dt)
	self.entity:turn(vec(0, 0, self.turn_speed * dt))
end

function Coin:on_touch(other)
	-- The chaser rolls through coins without taking them.
	if self.taken or not other:script("player") then
		return
	end
	self.taken = true
	Game.coins_left = Game.coins_left - 1
	audio.play("coin", { variation = 0.05 })
	particles.play("sparks", self.entity.position)
	self.entity:destroy()
	print("coins left: " .. Game.coins_left)
	if Game.coins_left == 0 then
		find("Camera"):script("camera"):celebrate()
	end
end

return Coin
