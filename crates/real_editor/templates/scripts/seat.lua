-- Looks out of a kart with the eyes of its driver, over the steering wheel. The
-- camera's `near` leaves out everything closer than the hands, like the cap.
local Seat = {
	active = true, -- switch_view.lua turns this on and off
	target = "Player",
	height = 0.72, -- above the middle of the kart
	back = 0.25, -- behind the middle of the kart
	down = 0.25, -- how far down it looks, in meters per meter ahead
}

function Seat:update()
	local kart = find(self.target)
	if not self.active or not kart then
		return
	end
	local entity, ahead = self.entity, kart.forward
	entity.position = kart.position - ahead * self.back + vec(0, self.height, 0)
	entity:look_at(entity.position + ahead - vec(0, self.down, 0))
end

return Seat
