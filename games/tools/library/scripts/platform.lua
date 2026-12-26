-- A platform that goes back and forth. Whoever stands on it goes along.
local Platform = {
	way = vec(4, 0, 0), -- where it goes to, seen from its place
	seconds = 3, -- from one end to the other
	pause = 0.8, -- seconds at each end
	ahead = 0, -- seconds that it is ahead of others
}

function Platform:start()
	self.home = self.entity.position
	self.clock = self.ahead
end

function Platform:fixed_update(dt)
	self.clock = self.clock + dt
	local whole = self.seconds + self.pause
	local at = self.clock % (whole * 2)
	local part = math.min((at % whole) / self.seconds, 1)
	-- Slowly at both ends.
	part = part * part * (3 - 2 * part)
	if at >= whole then
		part = 1 - part
	end
	self.entity.position = self.home + self.way * part
end

return Platform
