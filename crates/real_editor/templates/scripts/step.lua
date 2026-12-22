local Controls = require("controls")

-- Moves from square to square, and pushes crates. Walls and crates need a
-- Collider, so that the player can ask what is on a square.
local Step = {
	seconds = 0.12, -- for one step
	two_d = false, -- squares lie on X and Y instead of X and Z
}

-- The object that fills a square, or nil.
local function at(place, ignore)
	for _, object in ipairs(physics.at(place)) do
		if object ~= ignore then
			return object
		end
	end
end

function Step:slide(object, to)
	local from = object.position
	self.moving = true
	self:tween(self.seconds, function(part)
		object.position = from:lerp(to, part)
	end, { ease = "linear", done = function()
		self.moving = false
	end })
end

function Step:update()
	if self.moving then
		return
	end
	local want = Controls.move()
	local x, y = 0, 0
	if math.abs(want.x) > 0.5 then
		x = want.x > 0 and 1 or -1
	elseif math.abs(want.y) > 0.5 then
		y = want.y > 0 and 1 or -1
	else
		return
	end
	local step = self.two_d and vec(x, y, 0) or vec(x, 0, -y)
	local to = self.entity.position + step
	local there = at(to, self.entity)
	if there and there.name == "Crate" then
		-- A crate moves if the square behind it is free.
		if at(to + step, there) then
			return
		end
		self:slide(there, there.position + step)
		audio.play("click")
	elseif there then
		return
	end
	self:slide(self.entity, to)
end

return Step
