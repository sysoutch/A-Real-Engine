local Controls = require("controls")

-- Drives a car: up and down for speed, left and right to steer. Needs a
-- RigidBody. In 3D, lock its rotation around X and Z so that it cannot tip over.
-- A "Car" inside it rolls and steers its wheels by itself.
local Kart = {
	active = true, -- garage.lua turns this off while the player chooses
	top_speed = 16, -- meters per second
	acceleration = 12,
	turn_speed = 120, -- degrees per second at top speed
	backwards = 0.4, -- part of the top speed when backing up
	two_d = false, -- seen from above in a 2D game
}

function Kart:start()
	self.home = self.entity.position
end

function Kart:fixed_update(dt)
	local entity = self.entity
	local want = self.active and Controls.move() or vec()
	local forward = self.two_d and entity.up or entity.forward

	-- Starts from the real speed, so that a wall stops the car.
	local speed = entity.velocity:dot(forward)
	local goal = want.y * self.top_speed * (want.y < 0 and self.backwards or 1)
	local change = self.acceleration * dt
	speed = speed + math.max(-change, math.min(change, goal - speed))

	-- Steering needs speed, and turns the other way when backing up.
	local turn = -want.x * self.turn_speed * speed / self.top_speed
	entity.spin = self.two_d and vec(0, 0, turn) or vec(0, turn, 0)
	local velocity = forward * speed
	if not self.two_d then
		velocity.y = entity.velocity.y -- keeps falling
	end
	entity.velocity = velocity

	local shown = find("Speed")
	if shown then
		shown.text = math.floor(math.abs(speed) * 3.6 + 0.5) .. " km/h"
	end
	-- Fell off the world: back to the start.
	if entity.position.y < -10 then
		entity:teleport(self.home)
	end
end

return Kart
