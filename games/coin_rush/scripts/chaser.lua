local Game = require("game")

local Chaser = {
	speed = 2.5, -- meters per second
	rest = 2, -- seconds before it starts, and after it caught the player
	sight = 0, -- it sleeps until the player is this close. 0 is always awake
	leash = 9, -- meters that it goes away from the place where it sleeps
}

function Chaser:start()
	self.home = self.entity.position
	self.face = self.entity.children[2]
	self.mark = self.entity.children[3]
	self.waited = 0
	self.awake = self.sight == 0
	self.lost = 0
	self.tired = 0 -- seconds in which nothing wakes it
end

function Chaser:wake()
	self.awake = true
	self.lost = 0
	-- A moment to run away.
	self.waited = math.min(self.waited, self.rest - 0.8)
	audio.play("hit", { pitch = 1.4, position = self.entity.position })
	self:show("warning")
	self:after(1, function()
		self:show(nil)
	end)
end

-- It rolls home and is not interested any more, for a while.
function Chaser:sleep()
	self.awake = false
	self.tired = 2.5
end

function Chaser:show(icon)
	if self.mark then
		self.mark.icon = icon or ""
		self.mark.visible = icon ~= nil
	end
end

-- The ball rolls, but its face always looks at the player, or down in its
-- sleep.
function Chaser:update()
	local player = find("Player")
	if player then
		local way = player.position - self.entity.position
		way.y = 0
		if not self.awake then
			way = vec(0, -1.1, 1)
		end
		self.face:look_at(self.entity.position + way)
	end
end

function Chaser:fixed_update(dt)
	local player = find("Player")
	if not player or not Game.playing then
		return
	end
	local entity = self.entity
	self.waited = self.waited + dt
	if entity.position.y < -4 then
		entity:teleport(self.home)
	end
	local way = player.position - entity.position
	way.y = 0
	if self.sight > 0 then
		local far = way:length()
		local back = self.home - entity.position
		back.y = 0
		self.tired = self.tired - dt
		if self.awake and back:length() > self.leash then
			self:sleep()
		elseif far < self.sight then
			self.lost = 0
			if not self.awake and self.tired <= 0 then
				self:wake()
			end
		elseif self.awake and far > self.sight * 1.4 then
			self.lost = self.lost + dt
			if self.lost > 1.5 then
				self:sleep()
			end
		end
		if not self.awake then
			way = back
		end
	end
	if self.awake and self.waited < self.rest then
		return
	end
	local speed = self.speed
	if not self.awake then
		-- Home, and then it lies still.
		speed = math.min(speed, way:length() * 2)
	end
	local velocity = way:normalized() * speed
	if self.sight > 0 and velocity:length() > 0.1 then
		-- A guard does not roll off its place.
		local ahead = entity.position + way:normalized() * 0.7
		if not physics.raycast(ahead, vec(0, -1, 0), 1.6, entity) then
			velocity = vec()
		end
	end
	velocity.y = entity.velocity.y
	entity.velocity = velocity
end

function Chaser:on_touch(other)
	local player = other:script("player")
	if player and Game.playing and self.awake and self.waited >= self.rest then
		player:hurt("explosion")
		self.waited = 0
		if self.sight > 0 then
			self:sleep()
		end
	end
end

return Chaser
