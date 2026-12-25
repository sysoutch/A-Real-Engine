-- Tells the player what to do next: how to take off, when the wings stall, and
-- to land in the end. Belongs to the text that shows it.
local Pilot = {
	target = "Player",
	rings = "Ring", -- what there is to collect
}

local KEYS = {
	start = "Hold W for full throttle",
	up = "Now hold the up arrow to take off",
	stall = "Too slow! Let the nose sink, and more throttle",
	far = "Nothing but water out there. Turning back",
	land = "All rings! Now land on the runway",
	landed = "What a landing! Press R to fly again",
}
-- The same for those who play with fingers.
local FINGERS = {
	start = "Hold the plus for full throttle",
	up = "Now hold the arrow up to take off",
	landed = "What a landing!",
}

function Pilot:start()
	self.flew = false
end

function Pilot:says(plane)
	local flies = plane:script("plane")
	if flies.crashed then
		self.flew = false
		return nil
	elseif flies.lost then
		return "far"
	end
	local speed, stall = plane.air_speed, plane:get("PlanePhysics").stall_speed
	local all = #find_all(self.rings) == 0
	if plane.grounded then
		if self.flew and all then
			return "landed"
		elseif speed > stall * 1.05 and flies.throttle > 0.5 then
			return "up"
		end
		return flies.throttle < 0.9 and not self.flew and "start" or nil
	end
	-- Off the ground for good, and not only over a bump.
	self.flew = self.flew or plane.position.y > 6
	if plane.stalled > 0.5 then
		return "stall"
	end
	return all and "land" or nil
end

function Pilot:update()
	local plane = find(self.target)
	local says = plane and self:says(plane)
	self.entity.visible = says ~= nil
	if says then
		self.entity.text = input.touch() and FINGERS[says] or KEYS[says]
	end
end

return Pilot
