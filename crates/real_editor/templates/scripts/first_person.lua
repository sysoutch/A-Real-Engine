local Controls = require("controls")

-- Looks through the eyes of the player. The mouse, a finger or the right stick
-- turns the view. Click to catch the mouse, press Escape to let it go.
local FirstPerson = {
	active = true, -- switch_view.lua turns this on and off
	target = "Player",
	eye_height = 0.7, -- above the middle of the player
	turn = 0, -- degrees to the left at the start
	mouse_speed = 0.15, -- degrees per pixel
	stick_speed = 150, -- degrees per second
}

local SMALLEST = 0.001 -- a scale of zero would break what belongs to the body

function FirstPerson:start()
	self.tilt = 0
end

function FirstPerson:update(dt)
	local player = find(self.target)
	if not player then
		return
	end
	-- Nobody sees their own body from the inside.
	local size = self.active and SMALLEST or 1
	player.children[1].scale = vec(size, size, size)
	if not self.active then
		return
	end

	if input.key_pressed("escape") then
		self.free = true
	elseif input.mouse_pressed("left") and not ui.hovered() then
		self.free = false
	end
	input.lock_mouse(not self.free)

	local moved = Controls.look() * self.mouse_speed
	local stick = vec(input.pad_axis("right x"), -input.pad_axis("right y")) * self.stick_speed * dt
	self.turn = self.turn - moved.x - stick.x
	self.tilt = math.max(-85, math.min(85, self.tilt - moved.y - stick.y))

	self.entity.position = player.position + vec(0, self.eye_height, 0)
	self.entity.rotation = vec(self.tilt, self.turn, 0)
end

return FirstPerson
