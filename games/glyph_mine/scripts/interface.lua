local Game = require("game")
local Ascii = require("ascii")

-- Belongs to the object that everything on the screen is inside of, so it hears
-- about all buttons. Every level brings one, and the first of them stays.
local Interface = {
	fade_time = 0.45, -- seconds until the dark has fallen between levels
}

local QUALITY = { "Auto", "Low", "Medium", "High" }
local SCREENS = { "Home", "Levels", "Settings", "Paused", "Lost", "Done" }
-- The button that is chosen first when playing without a mouse.
local FIRST = { Home = "Play", Settings = "Sounds", Paused = "Go on", Lost = "Try again", Done = "Next" }
-- How wide the title and the levels next to each other are.
local WIDEST = 1170

-- What stands on the buttons, unless it was changed.
local LABELS = {
	Play = "Play", ["Choose level"] = "Levels", Options = "Settings", Quit = "Quit", Back = "Back",
	["Go on"] = "Go on", ["Start again"] = "Start again", ["Other level"] = "Levels", ["Pause settings"] = "Settings",
	["Main menu"] = "Main menu", ["Try again"] = "Try again", ["Lost levels"] = "Levels", ["Lost home"] = "Main menu",
	Next = "Next level", Again = "Again", ["Done levels"] = "Levels", ["Done home"] = "Main menu",
	Auto = "Auto", Low = "Low", Medium = "Medium", High = "High",
}
-- These stand out.
local MAIN = { Play = true, ["Go on"] = true, ["Try again"] = true, Next = true }
local BONE, GRAY = { 0.863, 0.791, 0.645, 1 }, { 0.366, 0.323, 0.246, 1 }
local HINT_TIME = 6 -- seconds for which a level says what it is about

function Interface:start()
	-- Each scene brings another one.
	if #find_all("Interface") > 1 then
		self.spare = true
		self.entity:destroy()
		return
	end
	self.entity:keep()
	self.entity:set("UiElement", { order = 1 })
	self.parts = {}
	self:collect(self.entity)
	self.drawn = {} -- how each button looks now
	self.labels = {}
	for name, label in pairs(LABELS) do
		self.labels[name] = label
	end
	self.base = {}
	for _, name in ipairs({ "Choices", "Cards", "Settings", "Paused", "Lost", "Done", "Back" }) do
		self:measure(self.parts[name])
	end
	Ascii.title(self.parts["Levels title"], "LEVELS", Ascii.AMBER)
	Ascii.title(self.parts["Settings title"], "SETTINGS", Ascii.AMBER)
	Ascii.title(self.parts["Paused title"], "PAUSED", Ascii.AMBER)
	Ascii.title(self.parts["Lost title"], "LOST", Ascii.RED)
	self.cards = {}
	for number = 1, #Game.levels do
		self.cards[number] = self:card(number)
	end
	self.fresh = true -- the level was not played yet
	self.ready = 0
	self.red = 0

	Game.load_progress()
	self:read_settings()
	-- A page in a browser cannot end itself.
	self.parts["Quit"].visible = platform() ~= "web"
	Game.level = Game.find_level()
	audio.music("music", { fade = 2 })
	self:open("Home")
end

function Interface:collect(object)
	for _, child in ipairs(object.children) do
		self.parts[child.name] = child
		self:collect(child)
	end
end

function Interface:card(number)
	local card = { entity = self.parts["Level " .. number] }
	for _, part in ipairs(card.entity.children) do
		card[part.name] = part
	end
	return card
end

------------------------------------------------------------ the grid of letters

-- Keeps how large everything in a window is, to make it larger for fingers.
function Interface:measure(part)
	local element, text = part:get("UiElement"), part:get("UiText")
	self.base[part] = {
		position = element.position, size = element.size, padding = element.padding, text = text and text.size,
		inside = part.children,
	}
	for _, child in ipairs(part.children) do
		self:measure(child)
	end
end

-- Makes a window and all inside `zoom` times as large as it was made. The
-- window itself stays where it is.
function Interface:zoom(part, zoom, inside)
	local base = self.base[part]
	local changes = {
		size = { base.size.x * zoom, base.size.y * zoom },
		padding = { base.padding.x * zoom, base.padding.y * zoom },
	}
	if inside then
		changes.position = { base.position.x * zoom, base.position.y * zoom }
	end
	part:set("UiElement", changes)
	if base.text then
		part:set("UiText", { size = base.text * zoom })
	end
	for _, child in ipairs(base.inside) do
		self:zoom(child, zoom, true)
	end
end

-- Moves something on the grid of its window, counted from 0.
function Interface:put(part, x, y, wide, high)
	local base = self.base[part]
	base.position = vec(x * Ascii.wide, y * Ascii.high)
	if wide then
		base.size = vec(wide * Ascii.wide, high * Ascii.high)
	end
end

-- How often one letter fits into something.
function Interface:cells(part)
	local size = self.base[part].size
	return math.floor(size.x / Ascii.wide + 0.5), math.floor(size.y / Ascii.high + 0.5)
end

local function state_of(part)
	return part.held and "held" or part.hovered and "hover" or nil
end

-- Draws what looks different now.
function Interface:draw(name, look, draw)
	if self.drawn[name] ~= look then
		self.drawn[name] = look
		draw()
	end
end

function Interface:draw_controls()
	for name, label in pairs(self.labels) do
		local part = self.parts[name]
		local state, chosen = state_of(part), name:lower() == self.quality
		self:draw(name, label .. tostring(state) .. tostring(chosen), function()
			local wide, high = self:cells(part)
			Ascii.button(part, wide, high, label, state, MAIN[name], chosen)
		end)
	end
	for name, value in pairs({ Sounds = Game.sound, Music = Game.music }) do
		local state = state_of(self.parts[name])
		self:draw(name, value .. tostring(state), function()
			Ascii.slider(self.parts[name .. " bar"], 32, value, state)
			self.parts[name .. " value"].text = value < 0.005 and "off" or math.floor(value * 100 + 0.5) .. "%"
		end)
	end
	local pause = state_of(self.parts["Pause"])
	self:draw("Pause", tostring(pause), function()
		Ascii.bracket(self.parts["Pause"], "||", pause)
	end)
	if self.screen == "Levels" then
		for number, card in ipairs(self.cards) do
			local state, done = state_of(card.entity), Game.progress[number].best
			self:draw("card" .. number, tostring(state) .. tostring(done) .. self.arranged, function()
				self:draw_card(card, state, done)
			end)
		end
	end
end

-- The frame of a level, with a line next to its map.
function Interface:draw_card(card, state, done)
	local wide, high = self:cells(card.entity)
	local sheet = Ascii.sheet(wide, high)
	local key = state and Ascii.BRIGHT or done and Ascii.AMBER or Ascii.DIM
	local line, corner, side = "-", "+", "|"
	if state then
		line, corner, side = "=", "#", "#"
	end
	sheet:frame(line, corner, side, key)
	if wide > high * 3 then
		for y = 2, high - 1 do
			sheet:dot(31, y, side, key)
		end
	else
		sheet:write(1, 11, corner .. line:rep(wide - 2) .. corner, key)
	end
	sheet:show(card.entity)
end

------------------------------------------------------------------- settings

local function set_volume(name, value)
	if name == "Music" then
		Game.music = value
		audio.set_volume("music", value)
	else
		Game.sound = value
		audio.set_volume("effects", value)
		audio.set_volume("interface", value)
	end
end

function Interface:read_settings()
	-- Phones start with a smaller picture, which letters do not survive. All of
	-- them together cost little, so they are always drawn in full.
	quality.set_part("resolution", "high")
	set_volume("Sounds", save.read("sound") or Game.sound)
	set_volume("Music", save.read("music") or Game.music)
	self.parts["Sounds"].value = Game.sound
	self.parts["Music"].value = Game.music
	local wanted = save.read("quality")
	if wanted then
		self:set_quality(wanted)
	end
end

function Interface:save_volume()
	save.write("sound", Game.sound)
	save.write("music", Game.music)
end

-- "Auto" starts high and steps down by itself on a slow computer.
function Interface:set_quality(name)
	quality.auto(name == "Auto")
	quality.set(name == "Auto" and "high" or name:lower())
end

function Interface:show_quality()
	local now = quality.is_auto() and "auto" or quality.get()
	-- The game offers no more than that, because the others look the same here.
	now = now == "ultra" and "high" or now == "lowest" and "low" or now
	self.quality = now
end

-------------------------------------------------------------------- screens

function Interface:open(name, from)
	Game.playing = false
	self.screen = name
	self.from = from
	for _, other in ipairs(SCREENS) do
		self.parts[other].visible = other == name
	end
	self.parts["Menu"].visible = true
	-- Levels and settings lead back to where they were opened.
	self.parts["Back"].visible = name == "Levels" or name == "Settings"
	-- The mine is seen behind all of them, but darker behind large ones.
	local dark = { Home = 0.12, Levels = 0.86, Lost = 0.6, Done = 0.55 }
	self.parts["Menu"]:set("UiPanel", { color = { 0.0006, 0.0006, 0.001, dark[name] or 0.72 } })
	self.parts["Banner"].visible = false
	self.parts["Status"].visible = name == "Paused"
	self.parts["Pause"].visible = false
	time.set_speed(self.fresh and 1 or self.ended and 1 or 0)
	if name == "Home" then
		self:fill_home()
	elseif name == "Levels" then
		self:fill_levels()
	elseif name == "Paused" then
		self.parts["Paused level"].text = self:level_name()
	end
	self.arranged = nil
	self:arrange()
	self:choose_first()
end

function Interface:choose_first()
	local first = self.parts[FIRST[self.screen] or ""]
	if self.screen == "Levels" then
		first = self.cards[Game.level].entity
	end
	ui.focus(self.with_keys and first or nil)
end

function Interface:close()
	self:save_volume()
	self.screen = nil
	Game.menu_shift = nil
	self.parts["Menu"].visible = false
	self.parts["Status"].visible = true
	self.parts["Pause"].visible = true
	ui.focus()
	time.set_speed(1)
	Game.playing = true
end

function Interface:back()
	self:save_volume()
	if self.from then
		self:open(self.from)
	elseif self.screen == "Paused" then
		self:close()
	end
end

function Interface:level_name()
	return Game.level .. "  " .. Game.levels[Game.level].name
end

-- Shows a word, with lines for what is missing.
function Interface:spell(part, text, colors)
	part:set("UiText", { text = text, colors = colors, palette = Game.palette(), color = { 1, 1, 1, 1 } })
end

function Interface:fill_home()
	local count, seconds = Game.finished()
	local line = "A dark mine, and a word that opens the door."
	if count == #Game.levels then
		line = "Every word found, in " .. Game.clock(seconds) .. ". Can you be faster?"
	elseif count > 0 then
		line = count .. " of " .. #Game.levels .. " words found."
	end
	self.parts["Tagline"].text = line
	self.labels["Play"] = count > 0 and count < #Game.levels and "Play level " .. Game.next_level() or "Play"
end

function Interface:fill_levels()
	for number, card in ipairs(self.cards) do
		local level, kept = Game.levels[number], Game.progress[number]
		local open = Game.is_open(number)
		card.entity.enabled = open
		card.Lock.visible = not open
		card.Name:set("UiText", { color = open and BONE or GRAY })
		-- The word is only told to those who found it.
		local text, colors = {}, {}
		for index = 1, #level.word do
			text[index] = kept.best and level.word:sub(index, index) or "_"
			colors[index] = kept.best and tostring(index) or "0"
		end
		self:spell(card.Word, table.concat(text, " "), table.concat(colors, " "))
		card.Best.text = kept.best and Game.clock(kept.best) or open and "No time yet" or "Finish level " .. number - 1
		card.Best:set("UiText", { color = kept.best and BONE or GRAY })
	end
end

-- Wide screens show the levels next to each other, others below each other.
function Interface:arrange()
	local size = ui.size()
	local now = tostring(size) .. tostring(input.touch())
	if self.arranged == now then
		return
	end
	self.arranged = now
	local high, touch = size.x < size.y, input.touch()
	-- Tablets that stand upright are high, but without room for everything
	-- that phones have below each other.
	local tower = size.y > 1.45 * size.x
	-- The title and the three levels next to each other need this much. On a
	-- tablet they are smaller.
	local fit = math.min((size.x - 48) / WIDEST, 1)
	local parts = self.parts
	-- A web page around the game shows a bar at the bottom, in two rows when it
	-- is narrow. Everything down there stands above it.
	local web = platform() == "web"

	-- Menus are as large as there is room, but never larger than fingers need.
	local wanted = high and 1.36 or touch and 1.15 or 1
	for _, name in ipairs({ "Settings", "Paused", "Lost", "Done" }) do
		local base = self.base[parts[name]].size
		self:zoom(parts[name], math.min(wanted, (size.x - 24) / base.x, (size.y - (web and 124 or 24)) / base.y))
		parts[name]:set("UiElement", { position = { 0, web and -50 or 0 } })
	end
	self:zoom(parts["Back"], wanted)
	self:zoom(parts["Choices"], high and 1.36 or 1)
	parts["Levels title"]:set("UiText", { size = tower and 13 or high and 8 or 11 })
	-- Next to the way back there is no room for it on high screens.
	parts["Levels title"]:set("UiElement", { position = { high and not tower and 90 or 0, tower and 160 or high and 48 or 34 } })

	-- On high screens the word has a row of its own.
	parts["Pause"]:set("UiElement", { size = { 100, high and 72 or 48 }, position = { -20, high and 8 or 12 } })
	parts["Spelled"]:set("UiElement", { position = { 0, high and 100 or 18 } })
	parts["Spelled"]:set("UiText", { size = high and 34 or 28 })
	parts["Time"]:set("UiElement", { position = { -130, high and 30 or 22 } })
	Ascii.edges(parts["Hurt"], size)

	parts["Title wide"].visible = not tower
	parts["Title high"].visible = tower
	parts["Title wide"]:set("UiText", { size = 15.5 * fit })
	parts["Tagline"]:set("UiElement", { position = { 0, tower and 620 or high and 180 or 236 } })
	-- On short phones it would stand on the letters of the wall.
	parts["Tagline"].visible = not tower or size.y > 1.95 * size.x
	parts["Choices"]:set("UiElement", {
		position = { 0, high and (web and -190 or -110) or (web and -112 or -44) },
	})
	if self.screen == "Home" then
		-- The hero is on the left and the door on the right, or only the hero.
		-- 5.5 meters are above and below the middle.
		Game.menu_shift = high and vec(0, 4.4) or vec(math.min(7.2, 5.5 * size.x / size.y - 1.7), 4)
	end

	local cards = parts["Cards"]
	for number, card in ipairs(self.cards) do
		if high then
			-- Below each other, with the texts next to the map.
			self:put(card.entity, 0, (number - 1) * 12, 55, 11)
			self:put(card.Name, 33, 2)
			self:put(card.Word, 33, 5)
			self:put(card.Best, 33, 8)
		else
			self:put(card.entity, (number - 1) * 33, 0, 31, 17)
			self:put(card.Name, 2, 11)
			self:put(card.Word, 2, 13)
			self:put(card.Best, 2, 15)
		end
	end
	self.base[cards].size = high and vec(55 * Ascii.wide, 35 * Ascii.high) or vec(97 * Ascii.wide, 17 * Ascii.high)
	self:zoom(cards, high and math.min((size.x - 24) / (55 * Ascii.wide), (size.y - (web and 400 or 260)) / (35 * Ascii.high)) or fit)
	cards:set("UiElement", { position = { 0, high and (web and -20 or 50) or 34 } })
	parts["Stick"]:set("UiElement", { position = { high and 255 or 40, high and (web and -190 or -150) or (web and -112 or -70) } })
	local banner = vec(0, web and -112 or -40)
	if high then
		banner = vec(0, web and -440 or -400) -- above the stick
	elseif input.touch() then
		banner = vec(self:is_narrow() and 125 or 0, web and -112 or -24) -- next to it
	end
	if high and not tower then
		banner = vec(0, 270 - size.y) -- below the word
	end
	parts["Banner"]:set("UiElement", { position = { banner.x, banner.y } })
end

-- Whether a long line does not fit, or not next to the stick.
function Interface:is_narrow()
	local size = ui.size()
	return size.x < (input.touch() and 1380 or 900)
end

--------------------------------------------------------------------- levels

-- The dark falls over the screen row by row, and out of it again. `part` is how
-- much of the screen it covers.
function Interface:fall(part, down)
	local size = ui.size()
	local rows = math.ceil(size.y / Ascii.high) + 4
	local row = math.floor(part * rows + 0.5)
	local fade, edge = self.parts["Fade"], self.parts["Fade edge"]
	fade.visible = row > 0
	local look = row .. tostring(down)
	if row == 0 or self.fallen == look then
		return
	end
	self.fallen = look
	-- What is still dark hangs from the top, and later stands on the ground.
	fade:set("UiElement", { anchor = down and "Top" or "Bottom", size = { 0, row * Ascii.high } })
	edge:set("UiElement", { anchor = down and "Bottom" or "Top", position = { 0, (down and 4 or -4) * Ascii.high } })
	Ascii.torn(edge, size, down)
end

-- Darkens the screen, shows a level anew and starts it, or opens the first menu
-- in front of it.
function Interface:go(number, home)
	if self.leaving then
		return
	end
	self.leaving = true
	Game.playing = false
	ui.focus()
	time.set_speed(1)
	self:tween(self.fade_time, function(part)
		self:fall(part, true)
	end, {
		done = function()
			for _, name in ipairs({ "Menu", "Status", "Pause", "Banner" }) do
				self.parts[name].visible = false
			end
			Game.reset(number)
			self.fresh, self.ended = true, false
			scene.load(Game.levels[number].scene)
			-- The old scene is still there for the rest of this frame.
			self:after(0.1, function()
				self.leaving = false
				if home then
					self:open("Home")
				else
					self:begin()
				end
				self:tween(self.fade_time, function(part)
					self:fall(1 - part, false)
				end)
			end)
		end,
	})
end

-- Starts the level that is shown.
function Interface:begin()
	self.fresh = false
	Game.hearts = Game.most_hearts
	self:close()
	local level = Game.levels[Game.level]
	self:write_banner(self:level_name(), level.hint)
	self.banner = HINT_TIME
end

-- What a level is about, in a frame with its name in the upper line.
function Interface:write_banner(name, hint)
	local size = ui.size()
	local zoom = input.touch() and 1.15 or 1
	local room = (size.x - (self:is_narrow() and size.x > size.y and 330 or 24)) / zoom
	local most = math.floor(room / Ascii.wide) - 4
	local lines, line = {}, ""
	for word in hint:gmatch("%S+") do
		if #line + #word + 1 > most then
			lines[#lines + 1], line = line, word
		else
			line = line == "" and word or line .. " " .. word
		end
	end
	lines[#lines + 1] = line
	local wide = #name + 6
	for _, text in ipairs(lines) do
		wide = math.max(wide, #text)
	end
	local sheet = Ascii.sheet(wide + 4, #lines + 2)
	sheet:frame("-", "+", "|", Ascii.GRAY)
	sheet:write(4, 1, "[ " .. name .. " ]", Ascii.AMBER)
	for index, text in ipairs(lines) do
		sheet:write(3, index + 1, text, Ascii.BONE)
	end
	sheet:show(self.parts["Banner"])
	self.parts["Banner"]:set("UiText", { size = Ascii.size * zoom })
end

function Interface:play(number)
	if self.fresh and number == Game.level then
		self:begin()
	else
		self:go(number)
	end
end

-- Called by the hero, who got out or has no heart left.
function Interface:over(won)
	Game.playing = false
	self.ended = true
	local record, before = Game.keep_round(won)
	self.parts["Pause"].visible = false
	audio.play(won and "win" or "lose")
	-- A moment to see what happened.
	self:after(won and 1.5 or 1.1, function()
		self.ready = time.now() + 0.4
		if won then
			self:show_won(record, before)
		else
			self:show_lost()
		end
	end)
end

function Interface:show_lost()
	local missing = #Game.word() - Game.count()
	self:spell(self.parts["Lost word"], Game.spelled())
	local help = missing == 0 and "The door was already open."
		or missing == 1 and "Only one letter was missing."
		or missing .. " letters were missing."
	self.parts["Lost help"].text = help
	self:open("Lost")
end

function Interface:show_won(record, before)
	local parts = self.parts
	local last = Game.level == #Game.levels
	Ascii.title(parts["Done title"], last and "FREE!" or "OPEN!", Ascii.GREEN)
	parts["Done says"].text = last and "You got out of the mine." or "The word opened the door."
	self:spell(parts["Done word"], Game.spelled())
	parts["Done time"].text = Game.clock(Game.seconds)
	parts["Done best"].text = Game.clock(Game.progress[Game.level].best)
	local help = "Your first time out of here."
	if record and before then
		help = "A new record! It was " .. Game.clock(before) .. "."
	elseif before then
		help = "Not your fastest round."
	end
	parts["Done help"].text = help
	parts["Done help"].visible = not last
	parts["All times"].visible = last
	if last then
		local lines = {}
		for number, level in ipairs(Game.progress) do
			local time = level.best and Game.clock(level.best) or "-"
			lines[number] = string.format("%-28s%6s", number .. "  " .. Game.levels[number].name, time)
		end
		parts["All times"].text = table.concat(lines, "\n")
	end
	-- There is no next level after the last one.
	parts["Next"].visible = not last
	MAIN["Done home"] = last
	self.drawn["Done home"] = nil
	FIRST.Done = last and "Done home" or "Next"
	self:open("Done")
end

-- The letters of a round that was not finished are kept too.
function Interface:leave()
	if not self.fresh and not self.ended then
		Game.keep_round(false)
	end
end

------------------------------------------------------------------ all the time

-- Notices whether somebody plays with keys or a gamepad, or with a mouse or
-- fingers.
function Interface:watch_keys()
	for _, key in ipairs({ "enter", "up", "down", "left", "right" }) do
		self.with_keys = self.with_keys or input.key_pressed(key)
	end
	for _, button in ipairs({ "a", "b", "start", "up", "down" }) do
		self.with_keys = self.with_keys or input.pad_pressed(button)
	end
	if input.touch() or input.mouse_pressed("left") then
		self.with_keys = false
	end
end

-- The stick for fingers.
function Interface:touch()
	local shown = input.touch() and Game.playing
	self.parts["Stick"].visible = shown
	-- On a phone there is a stick on the screen instead of keys.
	self.parts["Keys"].visible = self.screen == "Home" and not input.touch() and ui.size().x > ui.size().y
	Game.steer = vec()
	if not shown then
		return
	end
	local at = self.parts["Stick"].held_at
	if at then
		-- The knob stays inside of the ring.
		Game.steer = (at * 1.6):limited(1)
	end
	local knob = Game.steer * 58
	self.parts["Knob"]:set("UiElement", { position = { knob.x, -knob.y } })
end

function Interface:show_status(dt)
	if self.shown_hearts ~= Game.hearts then
		if self.shown_hearts and Game.hearts < self.shown_hearts and Game.playing then
			self.red = 1
		end
		self.shown_hearts = Game.hearts
		Ascii.hearts(self.parts["Hearts"], Game.hearts, Game.most_hearts)
	end
	-- The brackets jump at a new letter.
	self.jump = math.max((self.jump or 0) - dt, 0)
	local loud = math.floor(self.jump * 10) % 2 == 1
	local spelled = Game.level .. Game.count() .. tostring(loud)
	if self.shown_word ~= spelled then
		if self.shown_count and Game.count() > self.shown_count then
			self.jump = 0.8
		end
		self.shown_count, self.shown_word = Game.count(), spelled
		local text, colors = Game.spelled()
		text = (loud and "> " or "[ ") .. text .. (loud and " <" or " ]")
		self:spell(self.parts["Spelled"], text, "0 " .. colors .. " 0")
	end
	local clock = Game.clock(Game.seconds)
	self:draw("Time", clock, function()
		Ascii.bracket(self.parts["Time"], clock)
	end)
	self.red = math.max(self.red - dt * 2.6, 0)
	self.parts["Hurt"].visible = self.red > 0
	self.parts["Hurt"].opacity = self.red
end

function Interface:show_banner(dt)
	if not self.banner then
		return
	end
	local banner = self.parts["Banner"]
	if Game.playing then
		self.banner = self.banner - dt
		banner.visible = true
	end
	banner.opacity = math.max(math.min(self.banner * 2, (HINT_TIME - self.banner) * 4, 1), 0)
	if self.banner <= 0 then
		self.banner = nil
		banner.visible = false
	end
end

function Interface:update(dt)
	if self.spare then
		return
	end
	self:watch_keys()
	self:touch()
	self:show_quality()
	self:show_status(dt)
	self:show_banner(dt)
	self:arrange()
	self:draw_controls()
	if Game.runs() then
		Game.seconds = Game.seconds + dt
	end
	if self.leaving then
		return
	end
	if input.key_pressed("escape") or input.pad_pressed("start") then
		if Game.playing then
			self:open("Paused")
		else
			self:back()
		end
	elseif input.pad_pressed("b") and not Game.playing then
		self:back()
	end
end

local GOES = {
	Play = function(self) self:play(Game.next_level()) end,
	["Go on"] = function(self) self:close() end,
	["Try again"] = function(self) self:go(Game.level) end,
	["Main menu"] = function(self) self:go(Game.level, true) end,
	["Choose level"] = function(self) self:open("Levels", self.screen) end,
	Options = function(self) self:open("Settings", self.screen) end,
	Back = function(self) self:back() end,
	Pause = function(self) self:open("Paused") end,
	Next = function(self) self:go(Game.level + 1) end,
	Quit = function(self)
		self:save_volume()
		quit()
	end,
}
GOES["Again"] = GOES["Try again"]
GOES["Start again"] = GOES["Try again"]
GOES["Lost home"] = GOES["Main menu"]
GOES["Done home"] = function(self)
	-- After the last level, the first one is behind the menu again.
	self:go(Game.level == #Game.levels and 1 or Game.level, true)
end
GOES["Other level"] = GOES["Choose level"]
GOES["Lost levels"] = GOES["Choose level"]
GOES["Done levels"] = GOES["Choose level"]
GOES["Pause settings"] = GOES["Options"]

function Interface:on_click(button)
	if self.leaving or time.now() < self.ready then
		return
	end
	local name = button.name
	-- The stick is a button too, but does nothing when it is let go.
	if name == "Stick" or name == "Pause" and not Game.playing then
		return
	end
	audio.play("tick")
	local go = GOES[name]
	if go then
		-- Going somewhere else ends the round.
		if name == "Start again" or name == "Main menu" then
			self:leave()
		end
		go(self)
	elseif name:find("^Level %d") then
		self:leave()
		self:play(tonumber(name:match("%d+")))
	else
		self:set_quality(name)
		save.write("quality", name)
	end
end

function Interface:on_change(bar, value)
	set_volume(bar.name, value)
end

return Interface
