local Game = require("game")

-- A stone in the water that sinks when somebody stands on it, and comes back.
local Sinking = {
	holds = 0.7, -- seconds before it sinks
	speed = 1.3, -- meters per second
	depth = 1.8,
	stays = 1.2, -- seconds that it stays down
	radius = 1.3,
}

function Sinking:start()
	self.home = self.entity.position
	self.loaded = 0
	self.down = 0
	self.wait = 0
end

function Sinking:is_loaded()
	local player = find("Player")
	if not player or not player.grounded or not Game.playing then
		return false
	end
	local way = player.position - self.entity.position
	local near = vec(way.x, 0, way.z):length() < self.radius * self.entity.scale.x
	return near and way.y > 0.7 and way.y < 1.4
end

function Sinking:fixed_update(dt)
	if self.wait > 0 then
		self.wait = self.wait - dt
	elseif self.sinks then
		self.down = self.down + self.speed * dt
		if self.down >= self.depth then
			self.sinks, self.wait = false, self.stays
		end
	elseif self.down > 0 then
		self.down = math.max(self.down - self.speed * dt, 0)
	elseif self:is_loaded() then
		self.loaded = self.loaded + dt
		if self.loaded >= self.holds then
			self.sinks, self.loaded = true, 0
			audio.play("hit", { pitch = 0.6, volume = 0.6, position = self.home })
		end
	else
		self.loaded = 0
	end
	-- It trembles before it goes.
	local shake = self.loaded > 0 and math.sin(self.loaded * 45) * 0.03 or 0
	self.entity.position = self.home + vec(shake, -self.down - self.loaded * 0.12, 0)
end

return Sinking
