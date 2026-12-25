-- Looks out of a plane, and leans and climbs with it. hangar.lua knows where
-- that is for each plane.
local Cockpit = {
	active = true, -- switch_view.lua turns this on and off
	target = "Player",
	eyes = vec(0, 1.98, -1.2), -- from the middle of the plane, on the ground
	down = 4, -- degrees that the pilot looks down
}

function Cockpit:update()
	local plane = find(self.target)
	if not self.active or not plane then
		return
	end
	local entity, eyes = self.entity, self.eyes
	entity.position = plane.position + plane.right * eyes.x + plane.up * eyes.y - plane.forward * eyes.z
	entity.rotation = plane.rotation
	entity:turn(vec(-self.down, 0, 0))
end

return Cockpit
