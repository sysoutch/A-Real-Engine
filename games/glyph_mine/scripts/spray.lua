local Game = require("game")

-- Fire, sparks and splinters. Sparks and splinters fly from place to place on
-- a grid, written anew as one text. Letters of a fire are loose: each is a text
-- of its own that rises, sways, cools down and gets smaller.
local Spray = {
	kind = "dust",
	burning = true, -- only for fires
}

local WIDE, HIGH = 0.125, 0.25 -- the place of one letter, in meters
local WHITE = { 1, 0.95, 0.85, 1 }
local HOT = { { 0.30, 0.02, 0.01, 1 }, { 0.85, 0.09, 0.01, 1 }, { 1.4, 0.32, 0.03, 1 }, { 1.7, 0.75, 0.12, 1 }, { 1.9, 1.5, 0.7, 1 } }

-- `signs` are what a letter is one after the other in its life, `rise` how it
-- is pulled up or down.
local KINDS = {
	gem = { count = 40, speed = 5.5, life = 0.75, signs = "**+:.", colors = { WHITE } },
	door = { count = 60, speed = 6, life = 1.1, signs = "@*+x:.", colors = { WHITE, { 0.11, 1, 0.43, 1 }, { 0.3, 0.9, 1, 1 }, { 1, 0.6, 0.1, 1 } } },
	hurt = { count = 30, speed = 6, life = 0.6, signs = "#x*:.", colors = { { 1.6, 0.06, 0.08, 1 }, { 1.4, 0.3, 0.12, 1 } } },
	shade = { count = 44, speed = 3.6, life = 1.2, rise = 1.6, signs = "@&%~:.", colors = { { 0.45, 0.2, 1.5, 1 }, { 0.7, 0.5, 1.4, 1 } } },
	wood = { count = 34, speed = 6.5, life = 0.8, rise = -4, signs = "#=/\\-.", colors = { { 0.66, 0.32, 0.1, 1 }, { 0.9, 0.55, 0.28, 1 } } },
	dust = { count = 20, speed = 3.2, life = 0.6, signs = "o:,.", colors = { { 0.4, 0.37, 0.3, 1 } } },
	fire = { count = 50, speed = 5, life = 0.9, rise = 4, signs = "@#*^:.", colors = { HOT[5], HOT[4], HOT[3] } },
	torch = { flame = true, count = 15, wide = 0.34, high = 1.5 },
	bowl = { flame = true, count = 26, wide = 0.72, high = 1.75 },
}
-- What a letter of a fire is in its life, and how it glows.
local COOLING = {
	{ signs = "@#&%", color = { 2.0, 1.45, 0.7, 1 } },
	{ signs = "#%&$", color = { 1.9, 0.92, 0.2, 1 } },
	{ signs = "%x*{}", color = { 1.75, 0.55, 0.06, 1 } },
	{ signs = "*x+^", color = { 1.45, 0.28, 0.02, 1 } },
	{ signs = "+^*~", color = { 1.05, 0.14, 0.02, 1 } },
	{ signs = "^:'", color = { 0.6, 0.05, 0.01, 1 } },
	{ signs = "'.", color = { 0.32, 0.02, 0.01, 1 } },
}
local FLAME_SIZE = 0.36
local STEP = 1 / 30 -- how often letters of a fire move, in seconds

function Spray:start()
	local kind = KINDS[self.kind]
	self.about = kind
	self.time = 0
	if kind.flame then
		self.seed = math.random() * 30
		self.warm = self.burning
		return
	end
	self.wide, self.high = 41, 21
	local palette = kind.colors
	self.signs = kind.signs
	if self.kind == "gem" and Game.picked then
		-- The letter that was found flies apart into its own kind.
		palette = { WHITE, Game.picked.color }
		self.signs = Game.picked.letter:rep(2) .. "*+."
	end
	self.sparks = {}
	self:scatter(kind, #palette)
	self.entity:set("Text2d", { palette = palette })
end

function Spray:scatter(kind, colors)
	for index = 1, kind.count do
		local angle = (index + math.random()) / kind.count * math.pi * 2
		local speed = kind.speed * (0.25 + 0.75 * math.random())
		self.sparks[index] = {
			x = 0, y = 0,
			move_x = math.cos(angle) * speed, move_y = math.sin(angle) * speed,
			life = kind.life * (0.5 + 0.5 * math.random()),
			key = tostring(index % colors),
		}
	end
end

-- Smooth random hills between 0 and 1. They repeat after 32 steps.
local HILLS = {}
for at = 0, 32 * 32 - 1 do
	HILLS[at] = math.random()
end
local function hill(x, y)
	local left, low = math.floor(x), math.floor(y)
	local right, up = x - left, y - low
	right, up = right * right * (3 - 2 * right), up * up * (3 - 2 * up)
	local row, next_row = low % 32 * 32, (low + 1) % 32 * 32
	local a, b = left % 32, (left + 1) % 32
	local below = HILLS[row + a] * (1 - right) + HILLS[row + b] * right
	local above = HILLS[next_row + a] * (1 - right) + HILLS[next_row + b] * right
	return below * (1 - up) + above * up
end

-- A text with a sign for each part of its life, one below the other. Only one
-- of them is shown. To change that number costs far less than another text.
local function cooling_letter()
	local signs, keys, palette = {}, {}, {}
	for stage, look in ipairs(COOLING) do
		local sign = math.random(#look.signs)
		signs[stage], keys[stage], palette[stage] = look.signs:sub(sign, sign), tostring(stage - 1), look.color
	end
	return {
		text = table.concat(signs, "\n"), colors = table.concat(keys, "\n"), palette = palette, rows = 1,
		size = FLAME_SIZE, column = 0.5, font = "monospace", unlit = true,
	}
end

-- A letter starts anew at the bottom.
local side = math.random()
local function kindle(letter)
	letter.stage = 0
	-- One after the other at another place, so that they do not hide each other.
	side = (side + 0.618) % 1
	letter.side = side * 2 - 1
	letter.life = (0.55 + 0.5 * math.random()) * (1.2 - 0.65 * math.abs(letter.side))
	-- The middle of a fire is the highest.
	letter.high = (0.85 + 0.35 * math.random()) * (1 - 0.35 * math.abs(letter.side))
	letter.big = 0.8 + 0.4 * math.random()
	letter.seed = math.random() * 30
	return letter
end

function Spray:burn(dt)
	local about, time = self.about, self.time
	if not self.letters then
		-- A torch burns from the start. A bowl catches fire letter by letter.
		self.letters = {}
		for index = 1, about.count do
			self.letters[index] = kindle({ age = (self.warm and index or -index) / about.count })
		end
	end
	local from = self.entity.world_position
	for _, letter in ipairs(self.letters) do
		letter.age = letter.age + dt / letter.life
		if letter.age >= 1 then
			letter.age = letter.age % 1
			kindle(letter)
		end
		if letter.age >= 0 then
			local age = letter.age
			local sway = (hill(age * 1.7 - time * 1.4, self.seed) - 0.5) * 0.6 + (hill(age * 3, letter.seed) - 0.5) * 0.7
			local x = letter.side * about.wide * (0.75 + 0.9 * age * (1 - age) - 0.45 * age) + sway * age
			-- Young letters are in front.
			local place = from + vec(x, about.high * letter.high * age * (0.8 + 0.2 * age), 0.04 * (1 - age))
			local size = letter.big * (0.75 + 0.6 * math.min(age * 5, 1) - 0.85 * age)
			local stage = math.min(math.floor(age * #COOLING) + 1, #COOLING)
			if not letter.entity then
				letter.entity = spawn({ name = "Fire", Text2d = cooling_letter() }, place)
			end
			if stage ~= letter.stage then
				letter.stage = stage
				letter.entity.picture = stage - 1
			end
			letter.entity.position = place
			-- In a few steps only, because each size of a letter has to be drawn once.
			size = math.max(math.floor(size * 8 + 0.5), 1) / 8
			if size ~= letter.size then
				letter.size = size
				letter.entity.scale = vec(size, size, 1)
			end
		end
	end
end

function Spray:write_sparks()
	local letters, keys = {}, {}
	local line = self.wide + 1
	for at = 1, line * self.high - 1 do
		local sign = at % line == 0 and "\n" or " "
		letters[at], keys[at] = sign, sign
	end
	for _, spark in ipairs(self.sparks) do
		local x = math.floor(spark.x / WIDE + self.wide / 2) + 1
		local y = math.floor(self.high / 2 - spark.y / HIGH) + 1
		local age = self.time / spark.life
		if age < 1 and x >= 1 and x <= self.wide and y >= 1 and y <= self.high then
			local sign = math.floor(age * #self.signs) + 1
			local at = (y - 1) * line + x
			letters[at], keys[at] = self.signs:sub(sign, sign), spark.key
		end
	end
	self.entity:set("Text2d", { text = table.concat(letters), colors = table.concat(keys) })
end

function Spray:update(dt)
	if self.about.flame then
		self.wait = (self.wait or math.random() * STEP) + dt
		if self.wait < STEP or not self.burning then
			return
		end
		local passed = math.min(self.wait, 0.1)
		self.wait = 0
		self.time = self.time + passed
		-- Nobody sees what is not on the screen.
		local camera = find("Camera")
		local wide, high = camera:script("camera"):view()
		local away = camera.position - self.entity.world_position
		if math.abs(away.x) > wide / 2 + 1 or away.y > high / 2 + 2 or away.y < -high / 2 - 0.5 then
			return
		end
		self:burn(passed)
		return
	end
	self.time = self.time + dt
	if self.time > self.about.life then
		self.entity:destroy()
		return
	end
	local slower = math.exp(-dt * 3)
	for _, spark in ipairs(self.sparks) do
		spark.x = spark.x + spark.move_x * dt
		spark.y = spark.y + spark.move_y * dt
		spark.move_x = spark.move_x * slower
		spark.move_y = spark.move_y * slower + (self.about.rise or 0) * dt
	end
	self:write_sparks()
end

return Spray
