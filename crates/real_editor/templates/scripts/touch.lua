local Controls = require("controls")

-- Buttons on the screen for phones and tablets. Belongs to the object that the
-- buttons are inside of, and tells controls.lua which of them are held.
local Touch = {
	only_on_phones = true, -- hide the buttons where there is a keyboard
}

function Touch:start()
	local phone = platform() == "android" or platform() == "ios"
	self.entity.visible = phone or not self.only_on_phones
end

function Touch:update()
	for _, button in ipairs(self.entity.children) do
		local held = button.held
		Controls.tapped[button.name] = held and not Controls.held[button.name]
		Controls.held[button.name] = held
	end
end

return Touch
