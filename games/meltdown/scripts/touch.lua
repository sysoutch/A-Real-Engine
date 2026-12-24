local Controls = require("controls")

-- The stick and the buttons for phones and tablets, on the object that they
-- are inside of. They are hidden until a finger is used.
local Touch = {}

function Touch:update()
	local fingers = input.touch() and not Controls.paused
	self.entity.visible = fingers
	for _, name in ipairs({ "Fire", "Jump" }) do
		local held = fingers and find(name).held
		Controls.tapped[name] = held and not Controls.held[name]
		Controls.held[name] = held
	end
	local stick = find("Stick")
	local at = fingers and stick.held_at or vec()
	Controls.stick = vec(at.x, at.y):limited(1)
	find("Knob"):set("UiElement", { position = vec(Controls.stick.x * 56, -Controls.stick.y * 56) })
end

return Touch
