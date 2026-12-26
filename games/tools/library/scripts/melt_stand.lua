-- The gun turns and floats on its stand until someone takes it.
local Stand = {
	who = "Player", -- who may take it
	turn = 40, -- degrees per second
}

-- The part of an object that has this name.
local function part(object, name)
	for _, child in ipairs(object.children) do
		if child.name == name then
			return child
		end
	end
end

function Stand:start()
	self.shown = part(self.entity, "Shown gun")
	self.home = self.shown.position
	self.clock = 0
end

function Stand:update(dt)
	if self.taken then
		return
	end
	self.clock = self.clock + dt
	self.shown:turn(vec(0, self.turn * dt, 0))
	self.shown.position = self.home + vec(0, math.sin(self.clock * 2) * 0.04, 0)
end

function Stand:on_touch(other)
	if self.taken or other.name ~= self.who or find("Melt Gun in hand") then
		return
	end
	self.taken = true
	self.shown.active = false
	part(self.entity, "Glow").active = false
	particles.play("glitter", self.shown.world_position)
	audio.play("library/melt-gun/taken.wav")
	spawn("library/melt-gun/gun.prefab.ron", self.shown.world_position)
end

return Stand
