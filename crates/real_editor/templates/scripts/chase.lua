-- Stays behind a kart and turns with it.
local Chase = {
	active = true, -- switch_view.lua turns this on and off
	target = "Player",
	distance = 8, -- meters behind
	height = 3.5,
	softness = 0.15, -- seconds to catch up
}

function Chase:update(dt)
	local kart = find(self.target)
	if not self.active or not kart then
		return
	end
	local behind = kart.position - kart.forward * self.distance + vec(0, self.height, 0)
	local part = 1 - math.exp(-dt / self.softness)
	self.entity.position = self.entity.position:lerp(behind, part)
	self.entity:look_at(kart.position + vec(0, 1, 0))
end

return Chase
