-- Drives a car. The component "CarPhysics" does the hard part: springs, grip and
-- slides. This only tells it what the player wants. A "Car" inside it shows
-- its wheels where they really are.
local Kart = {
	active = true, -- garage.lua turns this off while the player chooses
	two_d = false, -- seen from above in a 2D game
	lowest = -10, -- further down, the car has fallen off the world
}

function Kart:start()
	self.home, self.heading = self.entity.position, self.entity.rotation
end

function Kart:fixed_update()
	local entity = self.entity
	if self.active then
		entity:drive(actions.value("Vehicle/Throttle"), actions.value("Vehicle/Steer"), actions.held("Vehicle/Handbrake"))
	else
		entity:drive(0, 0, true) -- it waits
	end
	if not self.two_d and entity.position.y < self.lowest then
		self:back()
	end
end

function Kart:update()
	if self.active and actions.pressed("Restart") then
		self:back()
	end
	local shown = find("Speed")
	if shown then
		shown.text = math.floor(math.abs(self.entity.car_speed) * 3.6 + 0.5) .. " km/h"
	end
end

-- To where it started.
function Kart:back()
	self.entity.rotation = self.heading
	self.entity:teleport(self.home)
end

return Kart
