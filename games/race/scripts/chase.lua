-- Stays behind a kart and turns with it. In a drift it looks where the kart goes,
-- so that one sees the kart from the side.
local Chase = {
	active = true, -- switch_view.lua turns this on and off
	target = "Player",
	distance = 8, -- meters behind
	height = 3.5,
	softness = 0.12, -- seconds to catch up
	drift = 0.5, -- how much it looks where the kart goes, from 0 to 1
}

-- Without up and down, so that bumps do not shake the picture.
local function level(way)
	return vec(way.x, 0, way.z)
end

function Chase:start()
	self.way = nil
end

function Chase:update(dt)
	local kart = find(self.target)
	if not self.active or not kart then
		self.way = nil
		return
	end
	local way = level(kart.forward):normalized()
	local moves = level(kart.velocity)
	if moves:length() > 4 and moves:dot(way) > 0 then
		way = way:lerp(moves:normalized(), self.drift):normalized()
	end
	local part = 1 - math.exp(-dt / self.softness)
	-- A kart that lies on its nose points nowhere.
	if way:length() > 0.5 then
		self.way = self.way and self.way:lerp(way, part):normalized() or way
	end
	if not self.way then
		return
	end
	local behind = kart.position - self.way * self.distance + vec(0, self.height, 0)
	local place = self.entity.position
	-- Fast karts must not get away, but up and down stays soft.
	self.entity.position = vec(behind.x, place.y + (behind.y - place.y) * part, behind.z)
	self.entity:look_at(vec(kart.position.x, self.entity.position.y - self.height + 1, kart.position.z))
end

return Chase
