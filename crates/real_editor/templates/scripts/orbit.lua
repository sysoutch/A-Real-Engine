local Controls = require("controls")

-- Stays behind the player and turns around them with the mouse, a finger or
-- the right stick. Click to catch the mouse, press Escape to let it go.
local Orbit = {
	active = true, -- switch_view.lua turns this on and off
	target = "Player",
	distance = 7, -- meters
	height = 1, -- looks at a place this far above the middle of the player
	turn = 0, -- degrees around the player at the start
	tilt = 20, -- degrees above the player at the start
	mouse_speed = 0.15, -- degrees per pixel
	stick_speed = 150, -- degrees per second
}

function Orbit:update(dt)
	local player = find(self.target)
	if not self.active or not player then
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
	self.tilt = math.max(-10, math.min(80, self.tilt + moved.y + stick.y))

	local turn, tilt = math.rad(self.turn), math.rad(self.tilt)
	local away = vec(math.sin(turn) * math.cos(tilt), math.sin(tilt), math.cos(turn) * math.cos(tilt))
	local middle = player.position + vec(0, self.height, 0)
	-- Never behind a wall: comes closer if something is in the way.
	local hit = physics.raycast(middle, away, self.distance, player)
	local distance = hit and math.max(hit.distance - 0.3, 0.5) or self.distance
	self.entity.position = middle + away * distance
	self.entity:look_at(middle)
end

return Orbit
