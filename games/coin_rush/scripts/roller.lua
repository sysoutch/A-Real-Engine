local Game = require("game")

-- A spiky ball that rolls from side to side, and does not care where the player
-- is.
local Roller = {
	way = vec(6, 0, 0), -- how far it rolls to both sides of its place
	seconds = 3, -- from one end to the other
	radius = 0.55,
}

function Roller:start()
	self.home = self.entity.position
	self.spikes = self.entity.children[1]
	self.face = self.entity.children[2]
	self.clock = 0
end

function Roller:fixed_update(dt)
	self.clock = self.clock + dt
	local part = -math.cos(self.clock / self.seconds * math.pi)
	local before = self.entity.position
	local place = self.home + self.way * part
	self.entity.position = place
	local moved = place.x - before.x
	self.spikes:turn(vec(0, 0, -math.deg(moved / self.radius)))
	local player = find("Player")
	if player and Game.playing and Game.touches(player, place, self.radius) then
		player:script("player"):hurt("explosion")
	end
end

function Roller:update()
	local player = find("Player")
	if player then
		local look = player.position
		look.y = self.entity.position.y
		self.face:look_at(look)
	end
end

return Roller
