local Controls = require("controls")

-- Looks through the eyes of the player. The mouse, a finger or the right stick
-- turns the view. Click to catch the mouse, press Escape to let it go.
local FirstPerson = {
	eye_height = 0.7, -- above the middle of the player
	turn = 0, -- degrees to the left at the start
	mouse_speed = 0.13, -- degrees per pixel
	stick_speed = 150, -- degrees per second
}

function FirstPerson:start()
	self.tilt = 0
end

function FirstPerson:update(dt)
	if input.key_pressed("escape") then
		self.free = true
	elseif input.mouse_pressed("left") and not ui.hovered() then
		self.free = false
	end
	input.lock_mouse(not self.free and not input.touch())

	local moved = Controls.look() * self.mouse_speed
	local stick = vec(input.pad_axis("right x"), -input.pad_axis("right y")) * self.stick_speed * dt
	self.turn = self.turn - moved.x - stick.x
	self.tilt = math.max(-85, math.min(85, self.tilt - moved.y - stick.y))
	self.entity.position = find("Player").position + vec(0, self.eye_height, 0)
	self.entity.rotation = vec(self.tilt, self.turn, 0)
end

return FirstPerson
