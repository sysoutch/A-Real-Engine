-- A statue that burns a little all the time. A click burns it away, and it comes back.
local Statue = {
	seconds = 1.5, -- how long it takes to burn away
	away = 1,      -- how long it is gone
}

function Statue:start()
	self.clicked = nil
end

-- Called by game.lua.
function Statue:burn()
	if not self.clicked then
		self.clicked = time.now()
		self.from = self.gone
	end
end

function Statue:update()
	-- Up and down between these two while nobody clicks.
	self.gone = 0.38 + 0.12 * math.sin(time.now() * 0.9)
	if self.clicked then
		local since = time.now() - self.clicked
		local back = since - self.seconds - self.away
		if back > self.seconds then
			self.clicked = nil
		elseif back > 0 then
			self.gone = 1 + (self.gone - 1) * back / self.seconds
		else
			self.gone = self.from + (1 - self.from) * math.min(since / self.seconds, 1)
		end
	end
	self.entity:set_shader("gone", self.gone)
end

return Statue
