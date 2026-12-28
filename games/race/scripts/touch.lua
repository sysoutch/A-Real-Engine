-- Buttons on the screen for phones and tablets. Belongs to the object that the buttons are
-- inside of. What each one does is in its component TouchControl, and under Input.
local Touch = {
	only_on_phones = true, -- hide the buttons until a finger is used
}

function Touch:update()
	local fingers = input.touch()
	self.entity.visible = fingers or not self.only_on_phones
	-- The list of keys helps nobody who has none.
	local help = find("Help")
	if help then
		help.visible = not fingers
	end
end

return Touch
