-- A stone that shakes when someone steps on it, falls, and comes back. The
-- script is on the area above the stone that notices who steps on it.
local Crumble = {
	holds = 0.7, -- seconds
	away = 3, -- seconds until it is back
	deep = 12, -- meters that it falls
}

function Crumble:start()
	self.stone = self.entity.parent
	self.home = self.stone.position
end

function Crumble:on_touch(other)
	-- Only what can walk, and only from above.
	if self.clock or not other:get("CharacterController") then
		return
	end
	if other.world_position.y > self.stone.world_position.y then
		self.clock = 0
		audio.play("library/crumbling-stone/crumble.wav", { position = self.stone.world_position })
		particles.play("dust", self.stone.world_position)
	end
end

function Crumble:fixed_update(dt)
	if not self.clock then
		return
	end
	self.clock = self.clock + dt
	local falls = self.clock - self.holds
	if falls < 0 then
		local shake = math.sin(self.clock * 70) * 0.03
		self.stone.position = self.home + vec(shake, 0, shake * 0.6)
	elseif falls < self.away then
		self.stone.position = self.home - vec(0, math.min(5 * falls * falls, self.deep), 0)
	else
		self.clock = nil
		self.stone:teleport(self.home)
	end
end

return Crumble
