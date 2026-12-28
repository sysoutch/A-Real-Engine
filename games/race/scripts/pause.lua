-- Stops the race, with the menu "Pause menu". Belongs to the object "Race". P, Escape,
-- Start on a gamepad and the button "Pause" open it, and so does leaving the window.
local Pause = {}

function Pause:start()
	find("Quit").visible = platform() ~= "web"
	self:show(false)
end

function Pause:show(paused)
	self.paused = paused
	find("Pause menu").visible = paused
	find("Pause").visible = not paused
	time.set_speed(paused and 0 or 1)
	ui.focus(paused and find("Continue") or nil)
end

function Pause:update()
	if input.pad_pressed("start") or input.key_pressed("p") or input.key_pressed("escape") then
		self:show(not self.paused)
	end
end

return Pause
