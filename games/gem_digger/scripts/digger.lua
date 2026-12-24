local Controls = require("controls")
local Game = require("game")

-- Digs into the ground where the player looks, and adds ground.
local Digger = {
	reach = 4.6, -- meters from the eyes
	radius = 1.05, -- of the hole that one stroke makes
	every = 0.26, -- seconds from stroke to stroke
	lowest = -6.6, -- below this the rock is too hard
}

function Digger:start()
	self.wait = 0
	self.swing = 0
	self.tool = find("Pickaxe")
	self.rest = self.tool.rotation
	self.place = self.tool.position
end

function Digger:update(dt)
	-- What was dug the last time is still there.
	if not self.loaded then
		self.loaded = true
		Game.load()
	end
	if input.key_pressed("r") or input.pad_pressed("select") or Game.refill then
		Game.refill = false
		Game.start_again()
		self.entity:script("walk"):back_home()
	end
	self.wait = self.wait - dt
	local dig, add = Controls.dig()
	if (dig or add) and self.wait <= 0 then
		self.wait = self.every
		self.swing = 1
		self:stroke(dig)
	end
	self:move_tool(dt)
	Game.keep(dt, dig or add)
end

function Digger:stroke(dig)
	local camera = find("Camera")
	local from, way = camera.world_position, camera.forward
	local hit = physics.raycast(from, way, self.reach, self.entity)
	if not hit then
		return
	end
	if dig then
		local place = hit.point + way * 0.4
		if place.y < self.lowest then
			audio.play("hit", { pitch = 2, variation = 0.1, volume = 0.6 })
			particles.play("sparks", hit.point, { scale = 0.4 })
			return
		end
		local kind = terrain.kind(hit.point - hit.normal * 0.2)
		if terrain.dig(place, self.radius, 0.5) > 0 then
			Game.changed = true
			audio.play("hit", { pitch = 0.65, variation = 0.25, volume = 0.7 })
			particles.play("dust", hit.point, { scale = kind == "sand" and 0.6 or 0.8 })
		end
	else
		-- Not where the player stands.
		if hit.point:distance(self.entity.position) > 1.7 and terrain.add(hit.point, 0.85, "auto", 0.4) > 0 then
			Game.changed = true
			audio.play("hit", { pitch = 0.45, variation = 0.15, volume = 0.5 })
			particles.play("dust", hit.point, { scale = 0.5 })
		end
	end
end

-- The pickaxe comes down and goes back up.
function Digger:move_tool(dt)
	self.swing = math.max(0, self.swing - dt / self.every)
	local down = math.sin(self.swing * self.swing * math.pi)
	local speed = self.entity.velocity
	local pace = math.min(1, vec(speed.x, 0, speed.z):length() / 5)
	local step = math.sin(time.now() * 9) * 0.012 * pace
	self.tool.rotation = self.rest + vec(-62 * down, 6 * down, 0)
	self.tool.position = self.place + vec(-0.06 * down, 0.04 * down + step, -0.12 * down)
end

return Digger
