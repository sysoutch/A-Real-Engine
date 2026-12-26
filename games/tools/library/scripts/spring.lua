-- Throws whoever steps on it into the air.
local Spring = {
	speed = 13, -- meters per second
}

-- The part of an object that has this name.
local function part(object, name)
	for _, child in ipairs(object.children) do
		if child.name == name then
			return child
		end
	end
end

function Spring:start()
	self.cushion = part(self.entity, "Cushion")
	self.high = self.cushion.position
end

function Spring:on_touch(other)
	if not (other:get("CharacterController") or other:get("RigidBody")) then
		return
	end
	local velocity = other.velocity
	velocity.y = self.speed
	other.velocity = velocity
	audio.play("jump", { pitch = 0.7, position = self.entity.world_position })
	self:tween(0.45, function(done)
		self.cushion.position = self.high - vec(0, 0.14 * (1 - done), 0)
	end, { ease = "back" })
end

return Spring
