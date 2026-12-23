local Game = require("game")

-- Comes out of the floor again and again.
local Spikes = {
	wait = 0, -- seconds that it starts later
}

local AROUND = 2.6 -- seconds from one time to the next
local TIPS, OUT, IN = 1.0, 1.45, 2.5 -- when the tips show, and the rest

function Spikes:start()
	self.time = self.wait
end

function Spikes:update(dt)
	local hero, script = Game.hero()
	if not hero or not Game.runs() then
		return
	end
	local now = self.time % AROUND
	self.time = self.time + dt
	local after = self.time % AROUND
	local out = after >= OUT and after < IN
	self.entity.picture = out and 2 or after >= TIPS and after < OUT and 1 or 0
	local far = hero.position - self.entity.position
	if now < OUT and out and far:length() < 9 then
		audio.play("spikes", { volume = 1 - far:length() / 9, variation = 0.1 })
	end
	if out and math.abs(far.x) < 1.25 and math.abs(far.y) < 0.65 then
		script:hurt(self.entity.position)
	end
end

return Spikes
