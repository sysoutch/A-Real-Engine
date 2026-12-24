local Controls = require("controls")

-- Buttons on the screen for phones and tablets. Belongs to the object that the
-- buttons are inside of, and tells controls.lua which of them are held.
local Touch = {
	only_on_phones = true, -- hide the buttons until a finger is used
}

function Touch:update()
	local fingers = input.touch()
	self.entity.visible = (fingers or not self.only_on_phones) and not Controls.paused
	-- The list of keys helps nobody who has none.
	local help = find("Help")
	if help then
		help.visible = not fingers
	end
	for _, button in ipairs(self.entity.children) do
		-- Nothing at all for a button that is hidden.
		local held = nil
		if self.entity.visible and button.visible then
			held = button.held
		end
		Controls.tapped[button.name] = held and not Controls.held[button.name]
		Controls.held[button.name] = held
	end
end

return Touch
