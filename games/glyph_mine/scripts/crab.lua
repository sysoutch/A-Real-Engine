local Game = require("game")

-- Walks to and fro between two things that stop it.
local Crab = {
	speed = 2.1, -- meters per second
	upright = false, -- up and down instead of from side to side
	rest = 0.35, -- seconds before it turns around
}

local TOUCH = vec(1.0, 0.8) -- how close it hurts, to the side and up

function Crab:start()
	self.figure = self.entity.children[1]
	self.way = self.upright and vec(0, 1) or vec(1, 0)
	self.walked = 0
	self.waits = 0
end

function Crab:update(dt)
	local hero, script = Game.hero()
	if not hero or not Game.runs() then
		return
	end
	local entity = self.entity
	local place = entity.position
	self.waits = self.waits - dt
	if self.waits <= 0 then
		if Game.free(place, self.way, 1.2) < 0.95 then
			self.way = self.way * -1
			self.waits = self.rest
		else
			place = place + self.way * (self.speed * dt)
			entity.position = Game.layer(place)
			self.walked = self.walked + self.speed * dt
			self.figure.picture = math.floor(self.walked * 5) % 4
		end
	end
	local far = hero.position - place
	if math.abs(far.x) < TOUCH.x and math.abs(far.y) < TOUCH.y then
		script:hurt(place)
	end
end

function Crab:crush()
	spawn("burst_hurt", self.entity.position + vec(0, 0.3, 1))
	self.entity:destroy()
end

return Crab
