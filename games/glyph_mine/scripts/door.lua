local Game = require("game")

-- Opens when the word is complete.
local Door = {
	bright = 1.5, -- the light that comes out
}

local GLANCE = 1.7 -- seconds for which the camera shows how it opens

function Door:start()
	for _, part in ipairs(self.entity.children) do
		self[part.name:lower()] = part
	end
	self.time = 0
	self:spell()
end

-- Above the door stands what the hero has of the word.
function Door:spell()
	local text, colors = Game.spelled()
	self.word:set("Text2d", { text = text, colors = colors, palette = Game.palette() })
	self.count = Game.count()
end

function Door:update(dt)
	if self.count ~= Game.count() then
		self:spell()
		if Game.complete() then
			self:swing()
		end
	end
	if not self.open then
		return
	end
	self.time = self.time + dt
	local light = math.min(self.time * 2, 1) * (1 + math.sin(self.time * 3) * 0.12)
	self.glow:set("Light2d", { intensity = self.bright * light })
	local hero, script = Game.hero()
	local place = self.entity.position
	local far = hero and hero.position - place
	if hero and Game.runs() and math.abs(far.x) < 0.95 and far.y < 0.75 and far.y > -0.5 then
		script:win()
	end
end

function Door:swing()
	local place = self.entity.position
	find("Camera"):script("camera"):glance(place + vec(0, 0.5), GLANCE)
	self:after(0.75, function()
		self.open = true
		self.entity.picture = 1
		audio.play("door")
		spawn("burst_door", place + vec(0, 1, 1))
	end)
end

return Door
