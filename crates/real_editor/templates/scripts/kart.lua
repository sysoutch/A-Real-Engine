local Controls = require("controls")

-- Drives a kart: up and down for speed, left and right to steer. Needs a
-- RigidBody. In 3D, lock its rotation around X and Z so that it cannot tip over.
-- Objects inside it whose names start with "Front wheel" and "Back wheel" roll,
-- front wheels also steer, and so does the one named "Steering wheel".
local Kart = {
	top_speed = 16, -- meters per second
	acceleration = 12,
	turn_speed = 120, -- degrees per second at top speed
	backwards = 0.4, -- part of the top speed when backing up
	two_d = false, -- seen from above in a 2D game
	wheel_size = 0.54, -- how tall a wheel is before it is scaled, in meters
	wheel_turn = 24, -- how far the front wheels steer, in degrees
	hand_turn = 40, -- how far the steering wheel turns, in degrees
}

local STEER_TIME = 0.08 -- seconds until the wheels follow the player

function Kart:start()
	self.home = self.entity.position
	self.speed, self.steer = 0, 0
	self.wheels = {}
	self:find_parts(self.entity)
end

-- Remembers what turns, wherever it is inside the kart.
function Kart:find_parts(object)
	for _, part in ipairs(object.children) do
		local name = part.name or ""
		local front = name:find("^Front wheel") ~= nil
		if front or name:find("^Back wheel") then
			-- The outside of a wheel looks to the right, so those on the left
			-- are turned around.
			local left = not self.two_d and part.position.x < 0
			local radius = self.wheel_size / 2 * part.scale.y
			table.insert(self.wheels, { part = part, front = front, left = left, radius = radius, rolled = 0 })
		elseif name == "Steering wheel" then
			self.steering, self.tilt = part, part.rotation.x
		else
			self:find_parts(part)
		end
	end
end

function Kart:fixed_update(dt)
	local entity = self.entity
	local want = Controls.move()
	local forward = self.two_d and entity.up or entity.forward

	-- Starts from the real speed, so that a wall stops the kart.
	local speed = entity.velocity:dot(forward)
	local goal = want.y * self.top_speed * (want.y < 0 and self.backwards or 1)
	local change = self.acceleration * dt
	speed = speed + math.max(-change, math.min(change, goal - speed))
	self.speed = speed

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

function Kart:update(dt)
	-- Left is positive, like every turn to the left.
	local want = -Controls.move().x
	self.steer = self.steer + (want - self.steer) * (1 - math.exp(-dt / STEER_TIME))
	local steer = self.steer * self.wheel_turn

	for _, wheel in ipairs(self.wheels) do
		local turn = wheel.front and steer or 0
		wheel.rolled = (wheel.rolled + math.deg(self.speed * dt / wheel.radius)) % 360
		if self.two_d then
			wheel.part.rotation = vec(0, 0, turn)
		elseif wheel.left then
			wheel.part.rotation = vec(wheel.rolled, 180 + turn, 0)
		else
			wheel.part.rotation = vec(-wheel.rolled, turn, 0)
		end
	end
	if self.steering then
		self.steering.rotation = vec(self.tilt, 0, self.steer * self.hand_turn)
	end
end

return Kart
