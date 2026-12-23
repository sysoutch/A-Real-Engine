local Game = require("game")
local Ascii = require("ascii")

-- A letter that was just found, large and made of itself. It climbs row by row,
-- and says how many of the word there are. Then it falls apart.
local Letter = {
	seconds = 1.5,
	rise = 6, -- rows
}

local ROW = 0.25 -- meters
local WIDE, HIGH = 12, 8
local HIDES = "\u{a0}" -- a space that hides the wall behind it
local GLOW = 1.7

function Letter:start()
	self.home = self.entity.position
	self.time = 0
	local picked = Game.picked or { letter = "A", color = { 1, 1, 1, 1 }, says = "" }
	self.sheet = Ascii.sheet(WIDE, HIGH)
	self.sheet:large(2, 1, picked.letter, "0")
	self.sheet:middle(7, picked.says, "1")
	if picked.heart then
		self.sheet:middle(8, "+ <3", "2")
	end
	-- When each of its letters comes and goes.
	self.order = {}
	for at = 1, WIDE * HIGH do
		self.order[at] = math.random()
	end
	local color = picked.color
	color = { color[1] * GLOW, color[2] * GLOW, color[3] * GLOW, 1 }
	self.entity:set("Text2d", { palette = { color, { 0.9, 0.82, 0.66, 1 }, { 1.4, 0.07, 0.1, 1 } } })
	self:write(0)
end

function Letter:write(part)
	local letters, keys = {}, {}
	for y = 1, HIGH do
		for x = 1, WIDE do
			local letter = self.sheet.letters[y][x]
			local order = self.order[(y - 1) * WIDE + x]
			if letter == " " then
				letter = HIDES
			end
			if order > part * 8 or order < (part - 0.7) / 0.3 then
				letter = " "
			elseif letter ~= HIDES and order < (part - 0.55) / 0.3 then
				letter = "."
			end
			letters[#letters + 1], keys[#keys + 1] = letter, self.sheet.keys[y][x]
		end
		letters[#letters + 1], keys[#keys + 1] = "\n", "\n"
	end
	self.entity:set("Text2d", { text = table.concat(letters), colors = table.concat(keys) })
end

function Letter:update(dt)
	self.time = self.time + dt
	local part = self.time / self.seconds
	if part >= 1 then
		self.entity:destroy()
		return
	end
	local up = math.floor((1 - (1 - part) ^ 2) * self.rise)
	self.entity.position = self.home + vec(0, up * ROW)
	self:write(part)
end

return Letter
