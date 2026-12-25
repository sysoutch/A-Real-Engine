-- Sleeps at its place until the player comes close, and then follows around
-- every wall. Who gets caught is back at the start. Needs a NavAgent.
local Slime = {
	sight = 7, -- meters
	reach = 1.3, -- how close is caught
	hops = 9, -- how quickly it hops
}

function Slime:start()
	self.home = self.entity.position
	self.body = self.entity.children[1]
	self.size = self.body.scale
	self.floor = self.body.position
	self.time = 0
	self.said = 0
	self.player = find("Player")
	self.beginning = self.player.position
end

function Slime:update(dt)
	local far = (self.player.position - self.entity.position):length()
	if self.awake then
		if far < self.reach then
			self:catch()
		elseif far > self.sight * 2 then
			self:go_home()
		end
	elseif far < self.sight then
		self.awake = true
		self.entity:walk_to(self.player)
		audio.play("jump", { pitch = 0.6 })
	end
	self:hop(dt)
	if self.said > 0 then
		self.said = self.said - dt
		-- Signs use the same box, and hide it when one leaves them.
		local message = find("Message")
		message.text = "The slime got you! It loses you if you run."
		message.visible = self.said > 0
	end
end

function Slime:catch()
	audio.play("jump", { pitch = 0.4 })
	self.player:teleport(self.beginning)
	self.said = 3
	self:go_home()
end

function Slime:go_home()
	self.awake = false
	self.entity:walk_to(self.home)
end

-- Its body is stretched and squashed while it walks, and breathes at rest.
function Slime:hop(dt)
	local moves = self.entity.walking
	self.time = self.time + dt * (moves and self.hops or 2)
	local wave = math.sin(self.time)
	local much = moves and 0.16 or 0.05
	local tall, wide = 1 + wave * much, 1 - wave * much * 0.5
	local size, place = self.size, self.floor
	self.body.scale = vec(size.x * wide, size.y * tall, size.z * wide)
	-- Its underside stays on the ground, or jumps a bit.
	local up = moves and math.max(wave, 0) * 0.25 or 0
	self.body.position = vec(place.x, place.y + (tall - 1) * 0.4 + up, place.z)
end

return Slime
