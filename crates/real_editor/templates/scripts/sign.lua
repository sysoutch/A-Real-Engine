-- Shows its text while the player stands close. Needs a Collider that is a
-- sensor, as large as "close" should be.
local Sign = {
	text = "Hello!",
}

function Sign:on_touch(other)
	if other.name == "Player" then
		local message = find("Message")
		message.text = self.text
		message.visible = true
	end
end

function Sign:on_leave(other)
	if other.name == "Player" then
		find("Message").visible = false
	end
end

return Sign
