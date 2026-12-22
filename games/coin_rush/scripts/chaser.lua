local Game = require("game")

local Chaser = {
	speed = 2.5, -- meters per second
	rest = 2, -- seconds before it starts, and after it caught the player
}

function Chaser:start()
	self.home = self.entity.position
	self.face = self.entity.children[2]
	self.waited = 0
end

-- The ball rolls, but its face always looks at the player.
function Chaser:update()
	local player = find("Player")
	if player then
		local way = player.position - self.entity.position
		way.y = 0
		self.face:look_at(self.entity.position + way)
	end
end

function Chaser:fixed_update(dt)
	local player = find("Player")
	if not player or not Game.playing then
		return
	end
	self.waited = self.waited + dt
	if self.waited < self.rest then
		return
	end
	local entity = self.entity
	local way = player.position - entity.position
	way.y = 0
	local velocity = way:normalized() * self.speed
	velocity.y = entity.velocity.y
	entity.velocity = velocity

	if entity.position.y < -4 then
		entity:teleport(self.home)
	end
end

function Chaser:on_touch(other)
	local player = other:script("player")
	if player and Game.playing and self.waited >= self.rest then
		player:hurt("explosion")
		self.waited = 0
	end
end

return Chaser
