local Controls = require("controls")

-- Stops the game and lets go of the mouse, with the menu "Pause menu". Belongs
-- to the object that everything on the screen is inside of. P, Escape, Start on
-- a gamepad and the button "Pause" open it, and so does the browser or another
-- window that takes the mouse away.
local Pause = {}

function Pause:start()
	self.wait = 0
	find("Quit").visible = platform() ~= "web"
	self:show(false)
end

function Pause:show(paused)
	Controls.paused = paused
	find("Pause menu").visible = paused
	find("Pause").visible = not paused
	time.set_speed(paused and 0 or 1)
	ui.focus()
end

function Pause:update()
	local held = input.mouse_locked()
	-- In browsers Escape first lets go of the mouse. Where the key arrives as
	-- well, it must not close the menu at once.
	self.wait = self.wait - 1
	local pad = input.pad_pressed("start")
	local asked = pad or input.key_pressed("p") or input.key_pressed("escape") and self.wait < 0
	if asked then
		self:show(not Controls.paused)
	elseif self.held and not held and not Controls.paused then
		self:show(true)
		self.wait = 15
	end
	if pad and Controls.paused then
		ui.focus(find("Continue"))
	end
	self.held = held
	input.lock_mouse(not Controls.paused)
end

function Pause:on_click(button)
	if button.name == "Pause" then
		self:show(true)
	elseif button.name == "Continue" or button.name == "Start again" then
		self:show(false)
	elseif button.name == "Quit" then
		quit()
	end
end

return Pause
