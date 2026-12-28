-- Drives a car along the road by itself. It looks ahead, brakes before bends, keeps away
-- from others, and turns back onto the road if it gets stuck.
local Rival = {
	active = false, -- race.lua turns this on at the start
	driver = "Rival", -- the name
	speed = 1, -- how much of its top speed it uses
	side = 0, -- meters to the right of the middle of the road
}

local GRIP = 13 -- how fast it takes bends
local STUCK = 1.6 -- seconds without getting on

function Rival:start()
	self.race = find("Race"):script("race")
	self.stuck = 0
end

function Rival:fixed_update(dt)
	local car = self.entity
	if not self.active then
		car:drive(0, 0, true)
		return
	end
	local fast = math.max(0, car.car_speed)
	local at, off = self.race:nearest(car.position, self.at)
	self.at = at

	local target, way = self.race:ahead(at, 5 + fast * 0.45)
	local right = vec(-way.z, 0, way.x)
	local goal = target + right * (self.side + self:room(right))
	local to = goal - car.position
	local ahead = car.forward
	-- Positive when the goal is on the right.
	local angle = math.atan(ahead.x * to.z - ahead.z * to.x, ahead.x * to.x + ahead.z * to.z)
	local steer = math.max(-1, math.min(1, angle * 2.4))

	-- How much the road turns until it could stop.
	local _, here = self.race:ahead(at, 2)
	local meters = 6 + fast * 0.8
	local _, there = self.race:ahead(at, 2 + meters)
	local turn = math.acos(math.max(-1, math.min(1, here:dot(there))))
	local most = math.sqrt(GRIP * meters / math.max(turn, 0.05))
	local wanted = math.min(car:get("CarPhysics").top_speed, most) * self.speed
	local throttle = math.max(-1, math.min(1, (wanted - fast) * 0.6))

	self.stuck = fast < 1 and self.stuck + dt or 0
	if self.stuck > STUCK or off > 14 or car.position.y < -8 then
		self:back(at)
		return
	end
	car:drive(throttle, steer)
end

-- Goes to the side when somebody slower is right in front.
function Rival:room(right)
	local car = self.entity
	for _, one in ipairs(self.race.cars) do
		local other = one.car
		local to = other.position - car.position
		if other.id ~= car.id and to:length() < 8 and to:normalized():dot(car.forward) > 0.75 then
			return to:dot(right) > 0 and -1.8 or 1.8
		end
	end
	return 0
end

function Rival:back(at)
	local place, way = self.race:ahead(at, 3)
	self.entity:look_at(self.entity.position + way)
	self.entity:teleport(place + vec(0, 1.2, 0))
	self.stuck = 0
end

return Rival
