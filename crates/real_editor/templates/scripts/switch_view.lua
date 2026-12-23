local Controls = require("controls")

-- Changes between two camera scripts of this object with a key or a button.
local SwitchView = {
	key = "v",
	first = "first_person", -- the names of the two script files
	second = "follow",
}

function SwitchView:update()
	if not Controls.change_view(self.key) then
		return
	end
	local first, second = self.entity:script(self.first), self.entity:script(self.second)
	first.active, second.active = second.active, first.active
	-- A view that turns with the mouse catches it again by itself.
	input.lock_mouse(false)
end

return SwitchView
