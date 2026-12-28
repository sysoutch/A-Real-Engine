-- Stays behind the player and turns around them with the mouse, a finger or
-- the right stick. Click to catch the mouse, press Escape to let it go.
local Orbit = {
	active = true, -- switch_view.lua turns this on and off
	target = "Player",
	distance = 7, -- meters
	height = 1, -- looks at a place this far above the middle of the player
	turn = 0, -- degrees around the player at the start
	tilt = 20, -- degrees above the player at the start
	look_speed = 1, -- 2 turns twice as fast
	softness = 0.25, -- seconds to go back after a wall was in the way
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

	-- Degrees. X is right, Y is up.
	local look = actions.vector("Look") * self.look_speed
	self.turn = self.turn - look.x
	self.tilt = math.max(-10, math.min(80, self.tilt - look.y))

	local turn, tilt = math.rad(self.turn), math.rad(self.tilt)
	local away = vec(math.sin(turn) * math.cos(tilt), math.sin(tilt), math.cos(turn) * math.cos(tilt))
	local middle = player.position + vec(0, self.height, 0)
	-- Never behind a wall: comes closer if something is in the way.
	local hit = physics.raycast(middle, away, self.distance, player)
	local room = hit and math.max(hit.distance - 0.3, 0.5) or self.distance
	-- At once, so that the wall is never seen from inside, and back softly.
	local near = self.near or room
	local distance = math.min(room, near + (room - near) * (1 - math.exp(-dt / self.softness)))
	self.near = distance
	self.entity.position = middle + away * distance
	self.entity:look_at(middle)
end

return Orbit
