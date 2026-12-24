local Aim = require("aim")

-- For what is only of use while the player turns the camera, such as the mark
-- in the middle of the screen: shown then, and hidden otherwise.
local Crosshair = {}

function Crosshair:update()
	self.entity.visible = Aim.looks()
end

return Crosshair
