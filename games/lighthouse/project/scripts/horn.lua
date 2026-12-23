-- Space sounds the horn of the lighthouse, and the gulls fly off.
local Horn = {
	reach = 12,
}

function Horn:update()
	if input.key_pressed("space") then
		audio.play("explosion", { pitch = 0.5 })
		local count = birds.scare(self.entity.position, self.reach)
		print(count .. " gulls fly off")
	end
end

return Horn
