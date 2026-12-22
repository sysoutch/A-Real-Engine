-- Looks out of a kart from the driver's seat.
local Seat = {
	active = true, -- switch_view.lua turns this on and off
	target = "Player",
	height = 1.1, -- above the middle of the kart
}

function Seat:update()
	local kart = find(self.target)
	if not self.active or not kart then
		return
	end
	local entity = self.entity
	entity.position = kart.position + vec(0, self.height, 0)
	entity:look_at(entity.position + kart.forward)
end

return Seat
