-- A coin to collect. If a text of the interface has the name in `label`, it
-- shows how many were taken.
local Coin = {
	who = "Player", -- who may take it
	worth = 1,
	label = "Coins",
	turn = 140, -- degrees per second
}

local taken = 0 -- by all coins together

function Coin:start()
	taken = 0
end

function Coin:update(dt)
	self.entity:turn(vec(0, self.turn * dt, 0))
end

function Coin:on_touch(other)
	if self.gone or other.name ~= self.who then
		return
	end
	self.gone = true
	taken = taken + self.worth
	local label = find(self.label)
	if label then
		label.text = tostring(taken)
	end
	audio.play("coin", { variation = 0.05 })
	particles.play("glitter", self.entity.world_position)
	self.entity:destroy()
end

return Coin
