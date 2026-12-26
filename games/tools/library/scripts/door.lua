-- A door that opens when someone comes near. As long as an object with the
-- name of its key is in the scene, it stays shut: whoever takes the key opens it.
local Door = {
	who = "Player", -- who may open it
	key = "Key", -- the name of its key. Without one in the scene, it just opens
	shuts = true, -- again, when nobody is near
	seconds = 0.8, -- to open
}

function Door:start()
	self.leaf = self.entity.parent
	self.open = 0
	self.goal = 0
end

function Door:on_touch(other)
	if other.name ~= self.who then
		return
	end
	if self.key ~= "" and find(self.key) then
		audio.play("library/locked-door/locked.wav", { position = self.leaf.world_position })
		return
	end
	self.goal = 1
	audio.play("library/locked-door/open.wav", { position = self.leaf.world_position })
end

function Door:on_leave(other)
	if other.name == self.who and self.shuts then
		self.goal = 0
	end
end

function Door:update(dt)
	if self.open == self.goal then
		return
	end
	local step = dt / self.seconds
	if self.goal > self.open then
		self.open = math.min(self.open + step, 1)
	else
		self.open = math.max(self.open - step, 0)
	end
	self.leaf:set("Prop", { open = self.open })
end

return Door
