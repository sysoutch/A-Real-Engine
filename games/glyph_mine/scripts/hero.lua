local Game = require("game")

local Hero = {
	speed = 4.6, -- meters per second
	lamp = 4.6, -- how far the lamp on the helmet shines
	safe = 1.5, -- seconds in which nothing hurts again
}

-- The first of the 7 pictures of each side, and those of the cheering.
local FRONT, BACK, SIDE, CHEER, GONE = 0, 7, 14, 21, 99
local RUNNING = 6 -- pictures, after the one that stands
local STRIDE = 0.34 -- meters for one picture

function Hero:start()
	physics.set_gravity(vec())
	for _, part in ipairs(self.entity.children) do
		if part.name == "Lamp" then
			self.light = part
		else
			self.figure = part
		end
	end
	self.light:set("Light2d", { range = self.lamp })
	self.first = FRONT
	self.way = 0 -- walked since it last stood still
	self.hurt_for = 0
	self.pushed = vec()
	self.left = false
end

function Hero:turn_to(move)
	if math.abs(move.x) > math.abs(move.y) * 1.05 then
		self.first = SIDE
		if (move.x < 0) ~= self.left then
			self.left = move.x < 0
			self.figure:set("Text2d", { mirrored = self.left })
		end
	elseif move.y ~= 0 then
		self.first = move.y > 0 and BACK or FRONT
	end
	-- Only the side is turned around.
	if self.first ~= SIDE and self.left then
		self.left = false
		self.figure:set("Text2d", { mirrored = false })
	end
end

function Hero:fixed_update(dt)
	local entity = self.entity
	if not Game.runs() then
		entity.velocity = vec()
		return
	end
	local want = (input.direction() + Game.steer):limited(1)
	entity.velocity = want * self.speed + self.pushed
	self.pushed = self.pushed * math.exp(-dt * 9)
end

function Hero:update(dt)
	local place = self.entity.position
	self.figure.position = vec(0, -0.42, -0.01 * (place.y - 0.42) + 0.002)
	if self.cheering then
		self.cheering = self.cheering + dt * 7
		self.figure.picture = CHEER + math.floor(self.cheering) % 4
		return
	end
	local move = self.entity.velocity - self.pushed
	if Game.runs() and move:length() > 0.4 then
		self:turn_to(move)
		local before = math.floor(self.way / STRIDE)
		self.way = self.way + move:length() * dt
		local step = math.floor(self.way / STRIDE)
		if step ~= before and step % (RUNNING / 2) == 0 then
			audio.play("step", { volume = 0.5, variation = 0.15 })
		end
		self.shown = self.first + 1 + step % RUNNING
	elseif Game.playing then
		self.way = 0
		self.shown = self.first
	end
	self.hurt_for = math.max(self.hurt_for - (Game.runs() and dt or 0), 0)
	local blinks = self.hurt_for > 0 and math.floor(self.hurt_for * 12) % 2 == 1
	self.figure.picture = (blinks or self.lost) and GONE or self.shown or FRONT
end

-- Called by everything that is dangerous. `from` is where it is.
function Hero:hurt(from)
	if self.hurt_for > 0 or not Game.runs() then
		return
	end
	local place = self.entity.position
	Game.hearts = Game.hearts - 1
	self.hurt_for = self.safe
	local away = vec(place.x - from.x, place.y - from.y)
	if away:length() < 0.05 then
		away = vec(0, 1)
	end
	self.pushed = away:normalized() * 11
	spawn("burst_hurt", vec(place.x, place.y + 0.6, 1))
	audio.play("hurt")
	find("Camera"):script("camera"):shake(0.35)
	if Game.hearts <= 0 then
		self.lost = true
		self.light:set("Light2d", { range = 1.6, intensity = 0.5 })
		find("Interface"):script("interface"):over(false)
	end
end

-- The hero is at the open door.
function Hero:win()
	self.cheering = 0
	if self.left then
		self.figure:set("Text2d", { mirrored = false })
	end
	find("Interface"):script("interface"):over(true)
end

return Hero
