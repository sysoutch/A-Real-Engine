-- Drives a car. The component "CarPhysics" does the hard part: springs, grip and
-- slides. This only tells it what the player wants. A "Car" inside it shows
-- its wheels where they really are.
local Kart = {
	active = true, -- garage.lua turns this off while the player chooses
	two_d = false, -- seen from above in a 2D game
	lowest = -10, -- further down, the car has fallen off the world
	sinks = 0.8, -- seconds in the water until it is back on land
}

local DEEP = 0.4 -- meters of water above the middle of the car
local SLOW = 1 -- meters per second: a car that stands in the water does not get out
local ENDS = 2 -- meters from its middle to its nose and its tail
local DRY = 1 -- meters above the water that count as land
local APART = 0.5 -- seconds between two places on land that it keeps
local KEPT = 3 -- it goes back to the oldest of so many, well before the shore

function Kart:start()
	self.home = { place = self.entity.position, heading = self.entity.rotation }
	self.land, self.since, self.wet = {}, 0, 0
end

function Kart:fixed_update(dt)
	local entity = self.entity
	if self.active then
		entity:drive(actions.value("Vehicle/Throttle"), actions.value("Vehicle/Steer"), actions.held("Vehicle/Handbrake"))
	else
		entity:drive(0, 0, true) -- it waits
	end
	if not self.two_d then
		self:keep_on_land(dt)
	end
end

function Kart:keep_on_land(dt)
	local entity = self.entity
	local place = entity.position
	local water_at = water.height(place)
	local deep = water_at and place.y < water_at - DEEP
	-- On the shore, its tail can be under water while its middle is not.
	local lowest = place.y - math.abs(entity.forward.y) * ENDS
	local stands = water_at and lowest < water_at and math.abs(entity.car_speed) < SLOW
	if deep or stands then
		if deep and self.wet == 0 then
			particles.play("splash", vec(place.x, water_at, place.z), { scale = 2 })
		end
		self.wet = self.wet + dt
	else
		self.wet = 0
	end
	if place.y < self.lowest or self.wet > self.sinks then
		self:back(self.land[1] or self.home)
		return
	end
	self.since = self.since + dt
	local dry = not water_at or place.y > water_at + DRY
	if self.since > APART and dry and entity.grounded and entity.up.y > 0.8 then
		self.since = 0
		table.insert(self.land, { place = place, heading = entity.rotation })
		if #self.land > KEPT then
			table.remove(self.land, 1)
		end
	end
end

function Kart:update()
	if self.active and actions.pressed("Restart") then
		self:back(self.home)
	end
	local shown = find("Speed")
	if shown then
		shown.text = math.floor(math.abs(self.entity.car_speed) * 3.6 + 0.5) .. " km/h"
	end
end

-- To where it started, or was last on land.
function Kart:back(to)
	self.entity.rotation = to.heading
	self.entity:teleport(to.place)
	self.land, self.since, self.wet = {}, 0, 0
end

return Kart
