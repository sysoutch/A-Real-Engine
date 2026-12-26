local Controls = require("controls")

-- Gets on the animal that stands close, and off again. What another script sets as
-- the velocity then moves the animal. Animals need a Mount.
local Rider = {
	animal = "Horse",
	reach = 3, -- meters
}

function Rider:nearest()
	local nearest
	local closest = self.reach
	for _, animal in ipairs(find_all(self.animal)) do
		local far = (animal.position - self.entity.position):length()
		if far < closest then
			nearest, closest = animal, far
		end
	end
	return nearest
end

function Rider:update()
	if not Controls.ride() then
		return
	end
	if self.entity.riding then
		self.entity:get_off()
		return
	end
	local animal = self:nearest()
	if animal then
		self.entity:ride(animal)
	end
end

return Rider
