local Controls = require("controls")

-- Flies an airplane. The component "PlanePhysics" does the hard part: wings that
-- only carry when air flows over them, and that stall when it is too slow.
-- This only tells it what the player wants. An "Airplane" on it or inside it
-- moves its propeller and rudders by itself.
local Plane = {
	two_d = false, -- seen from the side in a 2D game
	invert = false, -- up and down the other way around, like the stick of a real one
	faster = 0.7, -- how much of the throttle a second changes
	bump = 9, -- a crash, if it gets this much slower at once, in meters per second
	far = 600, -- meters from the start; from there on the plane turns back by itself
	sea = -0.3, -- lower than this it is in the water
	hum = 0.6, -- how loud the engine is
}

function Plane:start()
	self.home, self.heading = self.entity.position, self.entity.rotation
	self.throttle, self.engine = 0, 0
	self.before = vec(0, 0, 0)
end

function Plane:fixed_update(dt)
	local entity = self.entity
	if self.crashed then
		-- It stays where it is, or sinks.
		if self.crashed.y < 0 then
			self.crashed.y = self.crashed.y - dt
		end
		entity:teleport(self.crashed)
		entity:fly(0, 0, 0)
		return
	end
	local now = entity.velocity
	if (now - self.before):length() > self.bump then
		return self:crash("explosion", "explosion")
	elseif entity.position.y < self.sea then
		return self:crash("splash", "hit")
	end
	self.before = now

	local wants = Controls.fly()
	if self.invert then
		wants.pitch = -wants.pitch
	end
	self.throttle = math.max(0, math.min(1, self.throttle + wants.throttle * self.faster * dt))
	self:turn_back(wants)
	-- The flaps come out by themselves, to land and take off slowly.
	local slow = entity:get("PlanePhysics").stall_speed * 1.5
	self.flaps = entity.air_speed < slow and (self.throttle < 0.6 or entity.grounded)
	local brake = wants.brake or (self.throttle == 0 and wants.throttle < 0)
	entity:fly(self.throttle, wants.pitch, wants.roll, wants.yaw, self.flaps and 1 or 0, brake)
end

-- Out over the open sea there is nothing, so the plane leans towards home.
function Plane:turn_back(wants)
	local entity = self.entity
	local away = entity.position - self.home
	away.y = 0
	self.lost = away:length() > self.far
	if not self.lost or away:dot(entity.velocity) < 0 then
		return
	end
	if self.two_d then
		wants.pitch = 1 -- half a loop
	else
		local right = entity.right
		wants.roll = right:dot(away) > 0 and -0.8 or 0.8
	end
end

function Plane:update(dt)
	local entity = self.entity
	if Controls.restart() then
		self:back()
	elseif self.crashed then
		self.waits = self.waits - dt
		if self.waits < 0 then
			self:back()
		end
	end
	-- The engine needs a moment to follow, and so does its sound.
	local wanted = self.crashed and 0 or self.throttle
	self.engine = self.engine + (wanted - self.engine) * (1 - math.exp(-dt * 2.5))
	local speed = entity.air_speed
	entity:tune({
		volume = self.crashed and 0 or self.hum * (0.25 + 0.6 * self.engine),
		pitch = 0.55 + 0.45 * self.engine + speed * 0.004,
	})
	local shown = find("Flight")
	if shown then
		local height = math.max(0, entity.position.y - self.home.y)
		shown.text = math.floor(speed * 3.6 + 0.5) .. " km/h\n" .. math.floor(height + 0.5) .. " m high"
		find("Throttle").value = self.throttle
	end
end

function Plane:crash(effect, sound)
	local place = self.entity.position
	self.crashed, self.waits, self.throttle = place, 1.6, 0
	particles.play(effect, place + vec(0, 1, 0), { scale = 3 })
	particles.play("smoke", place + vec(0, 1, 0), { scale = 3 })
	audio.play(sound)
end

-- To where it started.
function Plane:back()
	local entity = self.entity
	self.crashed, self.throttle = nil, 0
	self.before = vec(0, 0, 0)
	entity.rotation = self.heading
	entity:teleport(self.home)
	entity:fly(0, 0, 0)
end

return Plane
