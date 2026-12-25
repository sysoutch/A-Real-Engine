-- Stays behind a plane and looks where it flies. It leans a little with the plane.
local FlyCamera = {
	active = true, -- switch_view.lua turns this on and off
	target = "Player",
	distance = 14, -- meters behind
	height = 4,
	softness = 0.2, -- seconds to catch up
	lean = 0.3, -- how much it leans with the plane, from 0 to 1
}

function FlyCamera:start()
	self.way, self.bank = nil, 0
end

function FlyCamera:update(dt)
	local plane = find(self.target)
	if not self.active or not plane then
		self.way = nil
		return
	end
	-- Where it flies and where it points are not the same.
	local way = plane.forward
	if plane.air_speed > 8 then
		way = way:lerp(plane.velocity:normalized(), 0.6):normalized()
	end
	local part = 1 - math.exp(-dt / self.softness)
	way = self.way and self.way:lerp(way, part) or way
	-- Straight up there is no left and right, so it never looks quite so high.
	way.y = math.max(-0.9, math.min(0.9, way.y))
	self.way = way:normalized()
	self.bank = self.bank + (plane.bank * self.lean - self.bank) * part

	local entity = self.entity
	local middle = plane.position + vec(0, 1.5, 0)
	local away = vec(0, self.height, 0) - self.way * self.distance
	-- Never inside a hill or under water.
	local hit = physics.raycast(middle, away, away:length(), plane)
	local place = middle + (hit and away:normalized() * math.max(hit.distance - 0.5, 3) or away)
	place.y = math.max(place.y, 1)
	entity.position = place
	entity:look_at(middle + self.way * self.distance)
	entity:turn(vec(0, 0, -self.bank))
end

return FlyCamera
