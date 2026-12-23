local Game = require("game")

-- Fire, sparks and splinters: letters that fly from place to place on a grid.
-- They are written anew as one text, so all of them stay in their rows.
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
	torch = { flame = true, wide = 8, high = 9 },
	bowl = { flame = true, wide = 12, high = 11 },
}
local FLAME = { ".", ":", "+", "*", "%", "#", "@" }
local FAR = 13 -- meters from the camera, where nobody sees a flame

function Spray:start()
	local kind = KINDS[self.kind]
	self.about = kind
	self.wide, self.high = kind.wide or 41, kind.high or 21
	self.wait = 0
	local palette = kind.flame and HOT or kind.colors
	if kind.flame then
		self.heat = {}
		for at = 1, self.wide * self.high do
			self.heat[at] = 0
		end
		self.steps = self.burning and self.high or 0
	else
		self.time = 0
		self.sparks = {}
		if self.kind == "gem" and Game.picked then
			-- The letter that was found flies apart into its own kind.
			palette = { WHITE, Game.picked.color }
			self.signs = Game.picked.letter:rep(2) .. "*+."
		end
		self:scatter(kind, #palette)
	end
	self.signs = self.signs or kind.signs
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

-- Heat climbs from row to row, a little to the side, and cools down.
function Spray:burn()
	local wide, high, heat = self.wide, self.high, self.heat
	local middle = (wide + 1) / 2
	for y = high, 2, -1 do
		for x = 1, wide do
			local from = math.max(1, math.min(wide, x + math.random(-1, 1)))
			heat[(y - 1) * wide + x] = math.max(heat[(y - 2) * wide + from] - math.random() * 2.1 / high, 0)
		end
	end
	for x = 1, wide do
		local edge = math.abs(x - middle) / middle
		heat[x] = self.burning and math.max(1.12 - edge * edge * 1.1 - math.random() * 0.3, 0) or 0
	end
end

function Spray:write_flame()
	local letters, keys = {}, {}
	for y = self.high, 1, -1 do
		for x = 1, self.wide do
			local heat = math.min(self.heat[(y - 1) * self.wide + x], 1)
			local sign = heat > 0.1 and math.min(math.ceil((heat - 0.1) / 0.9 * #FLAME), #FLAME) or 0
			letters[#letters + 1] = FLAME[sign] or " "
			keys[#keys + 1] = sign > 0 and tostring(math.min(math.floor(heat * 5), 4)) or " "
		end
		if y > 1 then
			letters[#letters + 1], keys[#keys + 1] = "\n", "\n"
		end
	end
	self.entity:set("Text2d", { text = table.concat(letters), colors = table.concat(keys) })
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
		self.wait = self.wait - dt
		if self.wait > 0 then
			return
		end
		self.wait = 0.085
		local camera = find("Camera")
		if self.steps == 0 and camera then
			local away = camera.position - self.entity.world_position
			if math.abs(away.x) > FAR or math.abs(away.y) > FAR then
				return
			end
		end
		self:burn()
		while self.steps > 0 do
			self.steps = self.steps - 1
			self:burn()
		end
		self:write_flame()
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
