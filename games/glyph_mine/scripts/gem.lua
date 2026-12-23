local Game = require("game")

-- Holds one letter of the word.
local Gem = {
	letter = 1, -- which one
}

local GLOW = 1.8

function Gem:start()
	self.home = self.entity.position
	self.time = self.letter * 1.7
	-- Brighter than a letter on the screen, so that it glows.
	local color = {}
	for part, value in ipairs(Game.colors[self.letter]) do
		color[part] = part < 4 and value * GLOW or value
	end
	self.entity:set("Text2d", { color = color })
end

function Gem:update(dt)
	self.time = self.time + dt
	self.entity.position = self.home + vec(0, 0.18 + math.sin(self.time * 2.6) * 0.12)
	-- It sparkles now and then.
	local picture = math.floor(self.time * 7) % 14
	self.entity.picture = picture < 4 and picture or 0
	local hero = Game.hero()
	if hero and Game.runs() and hero.position:distance(vec(self.home.x, self.home.y)) < 0.95 then
		Game.collect(self.letter, self.entity.position + vec(0, 0.5, 1))
		self.entity:destroy()
	end
end

return Gem
