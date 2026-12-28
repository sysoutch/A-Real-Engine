-- Looks ahead from a car: over the steering wheel of a kart, or over the hood.
-- garage.lua knows where that is.
local Seat = {
	active = true, -- switch_view.lua turns this on and off
	target = "Player",
	height = 0.77, -- above the middle of the car
	ahead = -0.25, -- ahead of its middle, or behind it
	down = 0.25, -- how far down it looks, in meters per meter ahead
}

function Seat:update()
	local kart = find(self.target)
	if not self.active or not kart then
		return
	end
	local entity, ahead, up = self.entity, kart.forward, kart.up
	entity.position = kart.position + ahead * self.ahead + up * self.height
	entity:look_at(entity.position + ahead - up * self.down)
end

return Seat
