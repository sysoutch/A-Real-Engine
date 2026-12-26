-- Brings whoever enters it to another place: to the object with the name in
-- `to`, or into another scene.
local Portal = {
	who = "Player",
	to = "", -- the name of an object, such as another portal
	scene = "", -- the name of a scene, instead of a place in this one
	turn = 40, -- degrees per second
}

local came -- who just came out of a portal, so that it does not go back at once

-- The part of an object that has this name.
local function part(object, name)
	for _, child in ipairs(object.children) do
		if child.name == name then
			return child
		end
	end
end

function Portal:start()
	came = nil
	self.swirl = part(self.entity, "Swirl")
end

function Portal:update(dt)
	self.swirl:turn(vec(0, 0, self.turn * dt))
end

function Portal:on_touch(other)
	if other.name ~= self.who or came == other.name then
		return
	end
	local goal = self.to ~= "" and find(self.to)
	if self.scene ~= "" then
		scene.load(self.scene)
	elseif goal then
		came = other.name
		audio.play("library/portal/through.wav")
		particles.play("magic", self.entity.world_position + vec(0, 1, 0))
		other:teleport(goal.world_position + vec(0, 1.2, 0))
		self:after(1, function()
			came = nil
		end)
	end
end

return Portal
