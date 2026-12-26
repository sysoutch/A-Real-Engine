-- A fire bowl that lights up when someone comes near. Who falls off the world
-- afterwards comes back to the bowl that was lit last.
local Checkpoint = {
	who = "Player",
	reach = 2.5, -- meters
	deep = 12, -- meters below the bowl that count as fallen
}

local last -- the one that was lit last

-- The part of an object that has this name.
local function part(object, name)
	for _, child in ipairs(object.children) do
		if child.name == name then
			return child
		end
	end
end

function Checkpoint:start()
	last = nil
	self.flame = part(self.entity, "Flame")
	self.glow = part(self.entity, "Glow")
end

function Checkpoint:update()
	local player = find(self.who)
	if not player then
		return
	end
	local place = self.entity.world_position
	if last == self and player.world_position.y < place.y - self.deep then
		player:teleport(self.back)
		player.velocity = vec(0, 0, 0)
	end
	if not self.lit and player.world_position:distance(place) < self.reach then
		self.lit = true
		self.back = player.world_position + vec(0, 0.1, 0)
		last = self
		self.flame:emit(true)
		self.glow:set("PointLight", { intensity = 16 })
		particles.play("magic", place + vec(0, 1, 0))
		audio.play("library/checkpoint/lit.wav", { position = place })
	end
end

return Checkpoint
