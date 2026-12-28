-- Turns slowly around itself.
local Turn = {
	speed = 32, -- degrees per second
}

function Turn:update(dt)
	self.entity:turn(vec(0, self.speed * dt, 0))
end

return Turn
