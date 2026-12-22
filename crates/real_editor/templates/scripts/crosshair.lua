local Aim = require("aim")

-- A mark in the middle of the screen, shown while the mouse turns the camera.
local Crosshair = {}

function Crosshair:update()
	self.entity.visible = Aim.looks()
end

return Crosshair
