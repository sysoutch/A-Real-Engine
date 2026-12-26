-- A chest that opens when someone comes near, once, and gives what is in it.
local Chest = {
	who = "Player", -- who may open it
	content = "library/coin/coin.prefab.ron", -- the prefab that comes out, or ""
	count = 3, -- how many of them
}

function Chest:start()
	self.box = self.entity.parent
	self.box:set("Prop", { open = 0 })
end

function Chest:on_touch(other)
	if self.opened or other.name ~= self.who then
		return
	end
	self.opened = true
	local place = self.box.world_position
	audio.play("library/treasure-chest/open.wav", { position = place })
	self:tween(0.7, function(part)
		self.box:set("Prop", { open = part })
	end, { ease = "out", done = function()
		particles.play("glitter", place + vec(0, 0.7, 0))
		self:give(place)
	end })
end

function Chest:give(place)
	if self.content == "" then
		return
	end
	for index = 1, self.count do
		local angle = index / self.count * math.pi * 2
		local side = vec(math.cos(angle), 0, math.sin(angle)) * 1.4
		spawn(self.content, place + side + vec(0, 0.8, 0))
	end
end

return Chest
