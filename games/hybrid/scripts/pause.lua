local Controls = require("controls")

-- Stops the game and lets go of the mouse, with the menu "Pause menu". Belongs
-- to the object that everything on the screen is inside of. P, Escape, Start on
-- a gamepad and the button "Pause" open it, and so does the browser or another
-- window that takes the mouse away. The looks and cameras can be chosen meanwhile.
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

-- Only cameras that turn with the mouse catch it.
local function wants_mouse()
	local camera = find("Camera")
	return camera:script("orbit").active or camera:script("first_person").active
end

function Pause:update()
	local held, wanted = input.mouse_locked(), wants_mouse()
	-- In browsers Escape first lets go of the mouse. Where the key arrives as
	-- well, it must not close the menu at once.
	self.wait = self.wait - 1
	local pad = input.pad_pressed("start")
	local asked = pad or input.key_pressed("p") or input.key_pressed("escape") and self.wait < 0
	if asked then
		self:show(not Controls.paused)
	elseif self.held and not held and wanted and not Controls.paused then
		self:show(true)
		self.wait = 15
	end
	if pad and Controls.paused then
		ui.focus(find("Continue"))
	end
	-- Lost to a camera that needs no mouse is not lost.
	self.held = held and wanted
	input.lock_mouse(wanted and not Controls.paused)
end

function Pause:on_click(button)
	if button.name == "Pause" then
		self:show(true)
	elseif button.name == "Continue" then
		self:show(false)
	elseif button.name == "Start again" or button.name == "Play again" then
		self:show(false)
		scene.restart()
	elseif button.name == "Quit" then
		quit()
	end
end

return Pause
