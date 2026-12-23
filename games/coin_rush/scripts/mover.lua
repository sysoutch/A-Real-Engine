-- Something to ride on that goes back and forth: a floe, a stone, a lift.
local Mover = {
	way = vec(3, 0, 0), -- how far it goes to both sides of its place
	seconds = 4, -- from one end to the other
	pause = 0.6, -- seconds at each end
	ahead = 0, -- seconds that it is ahead of others
}

function Mover:start()
	self.home = self.entity.position
	self.clock = self.ahead
end

-- From -1 to 1, slowly at both ends.
function Mover:part()
	local whole = self.seconds + self.pause
	local at = self.clock % (whole * 2)
	local back = at >= whole
	local part = math.min((at % whole) / self.seconds, 1)
	part = part * part * (3 - 2 * part) * 2 - 1
	return back and -part or part
end

function Mover:fixed_update(dt)
	self.clock = self.clock + dt
	self.entity.position = self.home + self.way * self:part()
end

return Mover
