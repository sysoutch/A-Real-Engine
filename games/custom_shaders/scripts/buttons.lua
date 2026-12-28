-- The two buttons at the bottom lead to the two places.
local Buttons = {}

function Buttons:on_click(button)
	find("Camera"):script("game"):go(button.name)
end

return Buttons
