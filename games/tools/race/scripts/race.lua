-- The race: start lights, laps, places and the end. Belongs to the object "Race". The
-- line that everyone follows is read from the object "Road", so a road that is changed
-- in the editor is still driven correctly.
local Race = {
	laps = 3,
	wait = 3, -- seconds before the start
}

local STEP = 1 -- meters between two points of the line
local NEAR = 30 -- how many points around the last one are looked at
local JUMP = 5 -- meters in one picture: a car that was put somewhere else
local PLACES = { "1st", "2nd", "3rd", "4th", "5th", "6th" }

-- A soft curve through b and c, as the road itself is drawn.
local function curve(a, b, c, d, t)
	local t2, t3 = t * t, t * t * t
	return (b * 2 + (c - a) * t + (a * 2 - b * 5 + c * 4 - d) * t2 + (b * 3 - a - c * 3 + d) * t3) * 0.5
end

function Race:start()
	self:read_road()
	self.cars = { { car = find("Player"), name = "You" } }
	for _, car in ipairs(find_all("Rival")) do
		self.cars[#self.cars + 1] = { car = car, name = car:script("rival").driver }
	end
	for _, one in ipairs(self.cars) do
		one.place = one.car.position
		one.at = self:nearest(one.place)
		-- All start behind the line.
		one.way = (one.at - self.line + #self.points // 2) % #self.points - #self.points // 2
	end
	self.time, self.left, self.count = 0, self.wait, nil
	self:let_go(false)
	find("Result").visible = false
end

function Race:read_road()
	local road = find("Road")
	local corners = road:get("Pathway").points
	self.points = {}
	local count = #corners
	for index = 1, count do
		local function corner(offset)
			return corners[(index + offset - 1) % count + 1]
		end
		local a, b, c, d = corner(-1), corner(0), corner(1), corner(2)
		local steps = math.max(1, math.floor(b:distance(c) / STEP + 0.5))
		for step = 0, steps - 1 do
			self.points[#self.points + 1] = road.position + curve(a, b, c, d, step / steps)
		end
	end
	self.line = self:nearest(find("Start line").position)
end

local function flat_distance(a, b)
	return (a.x - b.x) ^ 2 + (a.z - b.z) ^ 2
end

-- The point of the line that is closest, around the last one if that is known. Where the
-- road comes close to itself, a car then stays on its own part.
function Race:nearest(place, last)
	local count = #self.points
	local best, found = math.huge, last or 1
	for offset = last and -NEAR or 0, last and NEAR or count - 1 do
		local index = ((last or 1) + offset - 1) % count + 1
		local away = flat_distance(self.points[index], place)
		if away < best then
			best, found = away, index
		end
	end
	return found, math.sqrt(best)
end

-- A place on the line, so many meters after another one, and the way it leads there.
function Race:ahead(at, meters)
	local count = #self.points
	local index = (at + math.floor(meters + 0.5) - 1) % count + 1
	local here, after = self.points[index], self.points[index % count + 1]
	return here, (after - here):normalized()
end

function Race:let_go(on)
	self.running = on
	self.cars[1].car:script("kart").active = on
	for index = 2, #self.cars do
		self.cars[index].car:script("rival").active = on
	end
end

function Race:update(dt)
	if self.left > -1 then
		self:count_down(dt)
	end
	if not self.running then
		return
	end
	self.time = self.time + dt
	for _, one in ipairs(self.cars) do
		self:follow(one)
	end
	table.sort(self.cars, function(a, b)
		if a.done or b.done then
			return (a.done or math.huge) < (b.done or math.huge)
		end
		return a.way > b.way
	end)
	self:show()
end

function Race:count_down(dt)
	self.left = self.left - dt
	local count = math.ceil(self.left)
	if count == self.count then
		return
	end
	self.count = count
	local shown = find("Count")
	shown.visible = count > -1
	shown.text = count > 0 and tostring(count) or "Go!"
	if count >= 0 then
		audio.play("coin", { pitch = count > 0 and 0.6 or 1.2 })
	end
	if count == 0 then
		self:let_go(true)
	end
end

-- How far a car has come, in points of the line.
function Race:follow(one)
	local count = #self.points
	local place = one.car.position
	local jumped = flat_distance(place, one.place) > JUMP * JUMP
	local at = self:nearest(place, not jumped and one.at or nil)
	local moved = (at - one.at + count // 2) % count - count // 2
	-- Nobody gets further by being put back.
	if jumped and moved > NEAR then
		moved = moved - count
	end
	one.place = place
	one.at, one.way = at, one.way + moved
	if not one.done and one.way >= self.laps * count then
		one.done = self.time
		if one.name == "You" then
			self:finish()
		end
	end
end

local function clock(seconds)
	return string.format("%d:%04.1f", seconds // 60, seconds % 60)
end

function Race:place_of_player()
	for place, one in ipairs(self.cars) do
		if one.name == "You" then
			return place, one
		end
	end
end

function Race:show()
	local place, you = self:place_of_player()
	local lap = math.max(1, math.min(self.laps, you.way // #self.points + 1))
	find("Place").text = PLACES[place]
	find("Lap").text = string.format("Lap %d of %d", lap, self.laps)
	find("Time").text = clock(you.done or self.time)
end

function Race:finish()
	local place, you = self:place_of_player()
	-- It rolls to a stop behind the line.
	you.car:script("kart").active = false
	-- Sorting comes after this, so count who was here before.
	place = 1
	for _, one in ipairs(self.cars) do
		if one ~= you and one.done then
			place = place + 1
		end
	end
	audio.play("coin", { pitch = 0.8 })
	audio.play("jump")
	particles.play("confetti", you.car.position + vec(0, 2.5, 0), { scale = 2 })
	find("Result title").text = place == 1 and "You won!" or PLACES[place] .. " place"
	find("Result text").text = "Your time: " .. clock(self.time)
	find("Result").visible = true
	ui.focus(find("Race again"))
end

return Race
