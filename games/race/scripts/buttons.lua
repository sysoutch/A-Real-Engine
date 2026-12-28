-- What the buttons of the menus do. Belongs to the object that everything on the screen is
-- inside of.
local Buttons = {}

function Buttons:start()
	audio.music("music", { fade = 1 })
end

function Buttons:on_click(button)
	local pause = find("Race"):script("pause")
	if button.name == "Pause" then
		pause:show(true)
	elseif button.name == "Continue" then
		pause:show(false)
	elseif button.name == "Start again" or button.name == "Race again" then
		pause:show(false)
		scene.restart()
	elseif button.name == "Quit" then
		quit()
	end
end

return Buttons
