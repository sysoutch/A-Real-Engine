local Game = require("game")

-- Belongs to the object that everything on the screen is inside of, so it hears
-- about all buttons. Every level brings one, and the first of them stays.
local Interface = {
	fade_time = 0.3, -- seconds to go dark between levels
}

local QUALITY = { "Auto", "Low", "Medium", "High" }
local SCREENS = { "Home", "Levels", "Settings", "Paused", "Lost", "Done" }
-- The button that is chosen first when playing without a mouse.
local FIRST = { Home = "Play", Settings = "Sounds", Paused = "Go on", Lost = "Try again", Done = "Next" }
-- How wide the title and the levels next to each other are.
local WIDEST = 1168

-- What gets higher for fingers. Rows are as high as their buttons.
local BUTTONS = {
	"Home row", "Choose level", "Options", "Quit", "Back", "Start again", "Other level", "Pause settings", "Main menu",
	"Lost levels", "Lost home", "Done row", "Again", "Done levels", "Done home", "Quality row", "Auto", "Low",
	"Medium", "High",
}
-- These stand out, and are a little higher.
local MAIN = { "Play", "Go on", "Try again", "Next" }
local AMBER, BONE, GRAY = { 1, 0.456, 0.045, 1 }, { 0.863, 0.791, 0.645, 1 }, { 0.366, 0.323, 0.246, 1 }
local EDGE = { 0.069, 0.050, 0.030, 1 }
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
	self:show_volume()
	local wanted = save.read("quality")
	if wanted then
		self:set_quality(wanted)
	end
end

function Interface:save_volume()
	save.write("sound", Game.sound)
	save.write("music", Game.music)
end

function Interface:show_volume()
	local value = Game.sound
	self.parts["Sounds icon"].icon = value == 0 and "speaker-x" or value < 0.5 and "speaker-low" or "speaker-high"
end

-- "Auto" starts high and steps down by itself on a slow computer.
function Interface:set_quality(name)
	quality.auto(name == "Auto")
	quality.set(name == "Auto" and "high" or name:lower())
end

local function mark(button, chosen)
	button:set("UiPanel", { border = chosen and 3 or 1.5, border_color = chosen and AMBER or EDGE })
	button:set("UiText", { color = chosen and AMBER or BONE })
end

function Interface:show_quality()
	local now = quality.is_auto() and "auto" or quality.get()
	-- The game offers no more than that.
	now = now == "ultra" and "high" or now
	if self.quality == now then
		return
	end
	self.quality = now
	for _, name in ipairs(QUALITY) do
		mark(self.parts[name], name:lower() == now)
	end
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
	self.parts["Play"].text = count > 0 and count < #Game.levels and "Play level " .. Game.next_level() or "Play"
end

function Interface:fill_levels()
	for number, card in ipairs(self.cards) do
		local level, kept = Game.levels[number], Game.progress[number]
		local open = Game.is_open(number)
		card.entity.enabled = open
		card.entity:set("UiPanel", { border_color = kept.best and AMBER or EDGE })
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
		card.Best.icon = open and "timer" or "lock-key"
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
	local high = size.x < size.y
	-- The title and the three levels next to each other need this much. On a
	-- tablet they are smaller.
	local fit = math.min((size.x - 48) / WIDEST, 1)
	local parts = self.parts

	local tall = not input.touch() and 58 or high and 84 or 70
	for _, name in ipairs(BUTTONS) do
		local part = parts[name]
		part:set("UiElement", { size = { part:get("UiElement").size.x, tall } })
	end
	for _, name in ipairs(MAIN) do
		parts[name]:set("UiElement", { size = { 0, tall + 8 } })
	end
	parts["Pause"]:set("UiElement", { size = { high and 72 or 52, high and 72 or 48 } })
	-- On high screens the word has a row of its own.
	parts["Spelled"]:set("UiElement", { position = { 0, high and 104 or 18 } })
	parts["Time"]:set("UiElement", { position = { high and -108 or -84, 18 } })

	parts["Title wide"].visible = not high
	parts["Title high"].visible = high
	parts["Title wide"]:set("UiText", { size = 15.5 * fit })
	parts["Tagline"]:set("UiElement", { position = { 0, high and 620 or 236 } })
	-- On short phones it would stand on the letters of the wall.
	parts["Tagline"].visible = not high or size.y > 1.95 * size.x
	-- A web page around the game shows a bar at the bottom, in two rows when it
	-- is narrow. Everything down there stands above it.
	local web = platform() == "web"
	parts["Choices"]:set("UiElement", {
		size = { high and 560 or 420, 0 },
		position = { 0, high and (web and -190 or -110) or (web and -112 or -44) },
	})
	local half = high and 274 or 204
	for _, name in ipairs({ "Choose level", "Options" }) do
		parts[name]:set("UiElement", { size = { half, tall } })
	end
	if self.screen == "Home" then
		-- The hero is on the left and the door on the right, or only the hero.
		-- 5.5 meters are above and below the middle.
		Game.menu_shift = high and vec(0, 4.4) or vec(math.min(7.2, 5.5 * size.x / size.y - 1.7), 4)
	end

	local cards = parts["Cards"]
	cards:set("UiList", { direction = high and "Down" or "Right", gap = high and 26 or 20 })
	cards:set("UiElement", { position = { 0, high and (web and -20 or 50) or 34 } })
	for _, card in ipairs(self.cards) do
		if high then
			self:arrange_card(card, vec(672, 300), 15, vec(408, 264), vec(436, 56), 72, vec(21, 26))
		else
			self:arrange_card(card, vec(376, 184 + 228 * fit), 12.8, vec(348, 226), vec(22, 28 + 228 * fit), 50, vec(25, 24), fit)
		end
	end
	for _, name in ipairs({ "Paused", "Lost", "Done" }) do
		parts[name]:set("UiElement", { position = { 0, web and -46 or 0 } })
	end
	parts["Stick"]:set("UiElement", { position = { high and 255 or 40, high and (web and -190 or -150) or (web and -112 or -70) } })
	local banner = vec(0, web and -112 or -40)
	if high then
		banner = vec(0, web and -440 or -400) -- above the stick
	elseif input.touch() then
		banner = vec(self:is_narrow() and 125 or 0, web and -112 or -24) -- next to it
	end
	parts["Banner"]:set("UiElement", { position = { banner.x, banner.y } })
end

-- Whether a long line does not fit, or not next to the stick.
function Interface:is_narrow()
	local size = ui.size()
	return size.x < (input.touch() and 1380 or 900)
end

-- `name` is where its texts begin, `row` how far they are apart, and `sizes`
-- those of its name and its word. `fit` makes what goes from side to side
-- smaller.
function Interface:arrange_card(card, size, map, lock, name, row, sizes, fit)
	fit = fit or 1
	card.entity:set("UiElement", { size = { size.x * fit, size.y } })
	card.Map:set("UiText", { size = map * fit })
	card.Lock:set("UiElement", { size = { lock.x * fit, lock.y * fit } })
	card.Name:set("UiElement", { position = { name.x, name.y } })
	card.Name:set("UiText", { size = sizes.x * math.max(fit, 0.8) })
	card.Word:set("UiElement", { position = { name.x, name.y + row } })
	card.Word:set("UiText", { size = sizes.y * fit })
	card.Best:set("UiElement", { position = { name.x, name.y + row * 2 } })
end

--------------------------------------------------------------------- levels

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
	local fade = self.parts["Fade"]
	fade.visible = true
	self:tween(self.fade_time, function(part)
		fade.opacity = part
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
					fade.opacity = 1 - part
				end, {
					done = function()
						fade.visible = false
					end,
				})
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
	self.parts["Banner level"].text = self:level_name()
	self.parts["Banner level"].icon = level.icon
	self.parts["Banner hint"].text = self:wrapped(level.hint)
	self.banner = HINT_TIME
end

-- Breaks a line in two on screens that are too narrow for it.
function Interface:wrapped(text)
	if not self:is_narrow() or #text < 46 then
		return text
	end
	local at = #text // 2
	while text:sub(at, at) ~= " " do
		at = at + 1
	end
	return text:sub(1, at - 1) .. "\n" .. text:sub(at + 1)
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
	parts["Done title"].text = last and "Out of the mine!" or "The door is open"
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
		for number, level in ipairs(Game.progress) do
			parts["All time " .. number].text = level.best and Game.clock(level.best) or "-"
		end
	end
	parts["Next"].text = last and "Main menu" or "Next level"
	parts["Next"].icon = last and "house" or "arrow-right"
	parts["Done home"].visible = not last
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
		for index = 1, Game.most_hearts do
			local full = index <= Game.hearts
			self.parts["Heart " .. index]:set("UiIcon", { filled = full })
			self.parts["Heart " .. index].opacity = full and 1 or 0.4
		end
	end
	local spelled = Game.level .. Game.count()
	if self.shown_word ~= spelled then
		self.shown_word = spelled
		self:spell(self.parts["Spelled"], Game.spelled())
	end
	self.parts["Time"].text = Game.clock(Game.seconds)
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
	Next = function(self)
		local last = Game.level == #Game.levels
		self:go(last and 1 or Game.level + 1, last)
	end,
	Quit = function(self)
		self:save_volume()
		quit()
	end,
}
GOES["Again"] = GOES["Try again"]
GOES["Start again"] = GOES["Try again"]
GOES["Lost home"] = GOES["Main menu"]
GOES["Done home"] = GOES["Main menu"]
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
	self:show_volume()
end

return Interface
