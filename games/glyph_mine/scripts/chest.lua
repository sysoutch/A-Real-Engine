local Game = require("game")

-- Holds the last letter of the word, and a heart.
local Chest = {
	letter = 1,
}

function Chest:update()
	local hero = Game.hero()
	local place = self.entity.position
	if self.open or not hero or not Game.runs() then
		return
	end
	if hero.position:distance(vec(place.x, place.y + 0.4)) < 1.35 then
		self.open = true
		self.entity.picture = 1
		audio.play("chest")
		local heart = Game.hearts < Game.most_hearts
		Game.hearts = math.min(Game.hearts + 1, Game.most_hearts)
		self:after(0.25, function()
			Game.collect(self.letter, place + vec(0, 0.9, 1), heart)
		end)
	end
end

return Chest
