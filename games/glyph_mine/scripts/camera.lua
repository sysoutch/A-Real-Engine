local Game = require("game")

-- Follows the hero, and stays over the level.
local Camera = {
	tall = 11, -- meters from top to bottom
	narrow = 10, -- on high screens: meters from side to side
	softness = 0.16, -- seconds to catch up
	wide = 40, -- the size of the level
	high = 26,
}

local CLOSER = 0.7 -- how much of a glance at something is spent there

function Camera:start()
	self.shaken = 0
	self.strength = 0
end

-- How many meters fit on the screen.
function Camera:view()
	local size = ui.size()
	local shape = size.x / size.y
	local tall = math.max(self.tall, self.narrow / shape)
	if tall ~= self.shown then
		self.shown = tall
		self.entity:set("Camera", { projection = { height = tall } })
	end
	return tall * shape, tall
end

-- The middle of the picture, if `goal` should be seen. The rim is only rock.
function Camera:limited(goal)
	local wide, tall = self:view()
	local function limit(value, size, seen)
		local rim = seen * 0.5 - 1
		if size < rim * 2 then
			return size * 0.5
		end
		return math.max(rim, math.min(value, size - rim))
	end
	return vec(limit(goal.x, self.wide, wide), limit(goal.y, self.high, tall), 10)
end

function Camera:goal()
	local hero = find("Hero")
	local goal = hero and hero.position or self.entity.position
	if Game.menu_shift then
		-- Behind the first menu, the title is above the mine.
		self:view()
		return vec(goal.x, goal.y, 10) + Game.menu_shift
	end
	return self:limited(self.look or goal + vec(0, 0.6))
end

function Camera:update(dt)
	local goal = self:goal()
	local at = self.placed and self.at:lerp(goal, 1 - math.exp(-dt / self.softness)) or goal
	self.placed, self.at = true, at
	self.shaken = math.max(self.shaken - dt, 0)
	local shake = vec()
	if self.shaken > 0 then
		local far = self.strength * self.shaken
		shake = vec(math.random() - 0.5, math.random() - 0.5) * far
	end
	self.entity.position = at + shake
end

function Camera:shake(strength)
	self.shaken = 0.45
	self.strength = math.max(strength * 3, self.shaken > 0 and self.strength or 0)
end

-- Shows a place for a moment. Everything waits meanwhile.
function Camera:glance(place, seconds)
	self:task(function()
		wait(0.35)
		if not Game.playing then
			return
		end
		Game.watching = true
		self.softness, self.look = 0.3, place
		wait(seconds * CLOSER)
		self.look = nil
		wait(seconds * (1 - CLOSER))
		self.softness = Camera.softness
		Game.watching = false
	end)
end

return Camera
