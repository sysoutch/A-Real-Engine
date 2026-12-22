local Chaser = {
	speed = 2.5, -- meters per second
	rest = 2, -- seconds before it starts, and after it caught the player
}

function Chaser:start()
	self.wait_until = time.now() + self.rest
end

function Chaser:fixed_update()
	local player = find("Player")
	if not player or time.now() < self.wait_until then
		return
	end
	local entity = self.entity
	local way = player.position - entity.position
	way.y = 0
	local velocity = way:normalized() * self.speed
	velocity.y = entity.velocity.y
	entity.velocity = velocity
end

function Chaser:on_touch(other)
	local player = other:script("player")
	if player and time.now() >= self.wait_until then
		player:hurt()
		self.wait_until = time.now() + self.rest
	end
end

return Chaser
