-- Draws with letters: frames, buttons, bars and large words. Everything on the
-- screen stands on one grid of letters, like in a terminal.
local Ascii = {
	size = 20, -- of the letters
	wide = 12.05, -- the place of one letter of that size
	high = 25,
}

-- The colors, by their place in the palette.
local DIM, BONE, AMBER, BRIGHT, GRAY, RED, GREEN, DARK = "0", "1", "2", "3", "4", "5", "6", "7"
Ascii.DIM, Ascii.BONE, Ascii.AMBER, Ascii.BRIGHT = DIM, BONE, AMBER, BRIGHT
Ascii.GRAY, Ascii.RED, Ascii.GREEN, Ascii.DARK = GRAY, RED, GREEN, DARK
Ascii.palette = {
	{ 0.170, 0.110, 0.052, 1 },
	{ 0.863, 0.791, 0.645, 1 },
	{ 1, 0.456, 0.045, 1 },
	{ 1, 0.830, 0.380, 1 },
	{ 0.366, 0.323, 0.246, 1 },
	{ 1, 0.10, 0.12, 1 },
	{ 0.109, 1, 0.434, 1 },
	{ 0.060, 0.046, 0.030, 1 },
}

--------------------------------------------------------------- a sheet of paper

local Sheet = {}
Sheet.__index = Sheet

function Ascii.sheet(wide, high)
	local sheet = setmetatable({ wide = wide, high = high, letters = {}, keys = {} }, Sheet)
	for y = 1, high do
		sheet.letters[y], sheet.keys[y] = {}, {}
		for x = 1, wide do
			sheet.letters[y][x], sheet.keys[y][x] = " ", " "
		end
	end
	return sheet
end

-- One letter. What is outside of the sheet is left out.
function Sheet:dot(x, y, letter, key)
	if x >= 1 and x <= self.wide and y >= 1 and y <= self.high then
		self.letters[y][x], self.keys[y][x] = letter, key
	end
end

function Sheet:write(x, y, text, key)
	for index = 1, #text do
		self:dot(x + index - 1, y, text:sub(index, index), key)
	end
end

function Sheet:middle(y, text, key)
	self:write((self.wide - #text) // 2 + 1, y, text, key)
end

-- A frame. `line` is one of "-", "=" and "#", and `corner` what is at its ends.
function Sheet:frame(line, corner, side, key)
	local across = corner .. line:rep(self.wide - 2) .. corner
	self:write(1, 1, across, key)
	self:write(1, self.high, across, key)
	for y = 2, self.high - 1 do
		self:dot(1, y, side, key)
		self:dot(self.wide, y, side, key)
	end
end

-- The text and the color of each letter, as UiText and Text2d want them.
function Sheet:text()
	local letters, keys = {}, {}
	for y = 1, self.high do
		letters[y], keys[y] = table.concat(self.letters[y]), table.concat(self.keys[y])
	end
	return table.concat(letters, "\n"), table.concat(keys, "\n")
end

-- Shows the sheet on an element of the screen.
function Sheet:show(part)
	local text, colors = self:text()
	part:set("UiText", { text = text, colors = colors, palette = Ascii.palette, color = { 1, 1, 1, 1 } })
end

------------------------------------------------------------------- large words

-- Every letter is five wide and five high. Each sign is written twice, because
-- letters are twice as high as wide.
local FONT = {
	A = { " ### ", "#   #", "#####", "#   #", "#   #" },
	B = { "#### ", "#   #", "#### ", "#   #", "#### " },
	C = { " ####", "#    ", "#    ", "#    ", " ####" },
	D = { "#### ", "#   #", "#   #", "#   #", "#### " },
	E = { "#####", "#    ", "#### ", "#    ", "#####" },
	F = { "#####", "#    ", "#### ", "#    ", "#    " },
	G = { " ####", "#    ", "#  ##", "#   #", " ####" },
	H = { "#   #", "#   #", "#####", "#   #", "#   #" },
	I = { "#####", "  #  ", "  #  ", "  #  ", "#####" },
	J = { "  ###", "   # ", "   # ", "#  # ", " ##  " },
	K = { "#   #", "#  # ", "###  ", "#  # ", "#   #" },
	L = { "#    ", "#    ", "#    ", "#    ", "#####" },
	M = { "#   #", "## ##", "# # #", "#   #", "#   #" },
	N = { "#   #", "##  #", "# # #", "#  ##", "#   #" },
	O = { " ### ", "#   #", "#   #", "#   #", " ### " },
	P = { "#### ", "#   #", "#### ", "#    ", "#    " },
	Q = { " ### ", "#   #", "# # #", "#  # ", " ## #" },
	R = { "#### ", "#   #", "#### ", "#  # ", "#   #" },
	S = { " ####", "#    ", " ### ", "    #", "#### " },
	T = { "#####", "  #  ", "  #  ", "  #  ", "  #  " },
	U = { "#   #", "#   #", "#   #", "#   #", " ### " },
	V = { "#   #", "#   #", "#   #", " # # ", "  #  " },
	W = { "#   #", "#   #", "# # #", "## ##", "#   #" },
	X = { "#   #", " # # ", "  #  ", " # # ", "#   #" },
	Y = { "#   #", " # # ", "  #  ", "  #  ", "  #  " },
	Z = { "#####", "   # ", "  #  ", " #   ", "#####" },
	["!"] = { "  #  ", "  #  ", "  #  ", "     ", "  #  " },
}

-- Writes a word whose letters are made of themselves: the P of many P.
function Sheet:large(x, y, word, key)
	for index = 1, #word do
		local letter = word:sub(index, index)
		for row, line in ipairs(FONT[letter] or {}) do
			for column = 1, #line do
				if line:sub(column, column) ~= " " then
					self:write(x + (index - 1) * 12 + (column - 1) * 2, y + row - 1, letter .. letter, key)
				end
			end
		end
	end
end

function Ascii.title(part, word, key)
	local sheet = Ascii.sheet(#word * 12 - 2, 5)
	sheet:large(1, 1, word, key)
	sheet:show(part)
end

---------------------------------------------------------------------- controls

-- `state` is nil, "hover" or "held". The first choice of a menu is `main`, and
-- `chosen` is what a setting is at.
function Ascii.button(part, wide, high, label, state, main, chosen)
	local sheet = Ascii.sheet(wide, high)
	local loud = main or chosen
	if state == "held" then
		sheet:frame(".", ".", ":", AMBER)
	elseif state == "hover" then
		sheet:frame("=", "#", "#", BRIGHT)
	elseif loud then
		sheet:frame("#", "#", "#", AMBER)
	else
		sheet:frame("-", "+", "|", DIM)
	end
	local y = (high + 1) // 2
	sheet:middle(y, label, state and BRIGHT or loud and AMBER or BONE)
	if state then
		-- Arrows point at it from both sides, as long as there is room.
		local x = (wide - #label) // 2 + 1
		if x > 3 then
			sheet:dot(x - 2, y, ">", BRIGHT)
			sheet:dot(x + #label + 1, y, "<", BRIGHT)
		end
	end
	sheet:show(part)
end

-- A word in brackets, for what is on the screen while playing.
function Ascii.bracket(part, word, state)
	local sheet = Ascii.sheet(#word + 4, 1)
	sheet:write(1, 1, "[ ", state and AMBER or GRAY)
	sheet:write(3, 1, word, state and BRIGHT or BONE)
	sheet:write(#word + 3, 1, " ]", state and AMBER or GRAY)
	sheet:show(part)
end

function Ascii.slider(part, wide, value, state)
	local sheet = Ascii.sheet(wide, 1)
	local inside = wide - 2
	local knob = math.floor(value * (inside - 1) + 0.5) + 1
	sheet:dot(1, 1, "[", state and BRIGHT or GRAY)
	sheet:dot(wide, 1, "]", state and BRIGHT or GRAY)
	for x = 1, inside do
		sheet:dot(x + 1, 1, x < knob and "=" or x == knob and "@" or "-", x < knob and AMBER or x == knob and BRIGHT or DIM)
	end
	sheet:show(part)
end

local HEART = { " @@ @@ ", "@@@@@@@", " @@@@@ ", "   @   " }
local EMPTY = { " .. .. ", ".  '  .", " .   . ", "   '   " }

function Ascii.hearts(part, count, most)
	local sheet = Ascii.sheet(most * 9 - 2, 4)
	for index = 1, most do
		for y, line in ipairs(index <= count and HEART or EMPTY) do
			sheet:write(index * 9 - 8, y, line, index <= count and RED or GRAY)
		end
	end
	sheet:show(part)
end

-- Letters that come in from the edges when something hurts. `size` is that of
-- the screen.
function Ascii.edges(part, size)
	local wide, high = math.ceil(size.x / Ascii.wide), math.ceil(size.y / Ascii.high)
	local sheet = Ascii.sheet(wide, high)
	local signs = { "#", "%", "x", "!", ":" }
	for y = 1, high do
		for x = 1, wide do
			-- Letters are twice as high as wide.
			local far = math.min((math.min(x, wide - x + 1) - 1) / 2, math.min(y, high - y + 1) - 1) + math.random() * 1.6
			local sign = signs[math.floor(far) + 1]
			if sign then
				sheet:dot(x, y, sign, RED)
			end
		end
	end
	sheet:show(part)
end

-- The torn edge of the dark that falls over the screen between two levels.
function Ascii.torn(part, size, down)
	local wide = math.ceil(size.x / Ascii.wide)
	local sheet = Ascii.sheet(wide, 4)
	local signs = { "@#%", "#%x*", "*+x: ", ":. ' . " }
	local keys = { GRAY, DIM, DIM, DARK }
	for y = 1, 4 do
		local row = down and y or 5 - y
		for x = 1, wide do
			local at = math.random(#signs[row])
			sheet:dot(x, y, signs[row]:sub(at, at), keys[row])
		end
	end
	sheet:show(part)
end

return Ascii
