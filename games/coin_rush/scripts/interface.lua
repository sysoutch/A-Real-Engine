local Game = require("game")

-- Belongs to the object that everything on the screen is inside of, so it hears
-- about all buttons. It is in the first scene and stays while the levels change.
local Interface = {
	fade_time = 0.3, -- seconds to go dark between levels
}

local QUALITY = { "Auto", "Lowest", "Low", "Medium", "High", "Ultra" }
local SCREENS = { "Home", "Levels", "Settings", "Paused", "Done", "Won" }
-- The button that is chosen first when playing without a mouse.
local FIRST = { Home = "Play", Settings = "Volume", Paused = "Go on", Done = "Next", Won = "All levels" }
-- What gets higher for fingers. The rows are as high as their buttons.
local BUTTONS = {
	"Choose level", "Options", "Quit", "Back", "Pause", "Status", "Start again", "Other level", "Pause settings",
	"Main menu", "Again", "Done levels", "Home button", "Stylized", "Low poly", "Auto", "Lowest", "Low", "Medium",
	"High", "Ultra", "Start again row", "Pause settings row", "Again row", "Quality row", "Style row",
}
local GOLD, WHITE, GRAY = { 1, 0.72, 0.15, 1 }, { 1, 1, 1, 1 }, { 0.62, 0.69, 0.80, 1 }

function Interface:start()
	-- The first scene brings another one each time it is loaded.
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
	self.coins, self.seconds = 0, 0
	self.fresh = true -- the level was not played yet
	self.ready = 0

	Game.load_progress()
	self:read_settings()
	-- A page in a browser cannot end itself.
	self.parts["Quit"].visible = platform() ~= "web"
	Game.level = Game.find_level()
	audio.music("music", { fade = 2 })
	if Game.wanted then
		self.parts["Menu"].visible = false
		self:go(Game.wanted)
	else
		self:open("Home")
	end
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
		for _, inner in ipairs(part.children) do
			card[inner.name] = inner
		end
	end
	return card
end

------------------------------------------------------------------- settings

local function set_volume(name, value)
	if name == "Music" then
		Game.music = value
		audio.set_volume("music", value)
	else
		Game.volume = value
		audio.set_volume("effects", value)
		audio.set_volume("interface", value)
	end
end

function Interface:read_settings()
	set_volume("Volume", save.read("volume") or Game.volume)
	set_volume("Music", save.read("music") or Game.music)
	self.parts["Volume"].value = Game.volume
	self.parts["Music"].value = Game.music
	self:show_volume()
	local wanted = save.read("quality")
	if wanted then
		self:set_quality(wanted)
	end
	if save.read("style") then
		style.set(save.read("style"))
	end
end

function Interface:save_volume()
	save.write("volume", Game.volume)
	save.write("music", Game.music)
end

function Interface:show_volume()
	local value = Game.volume
	local icon = value == 0 and "speaker-x" or value < 0.5 and "speaker-low" or "speaker-high"
	self.parts["Volume icon"].icon = icon
end

-- "Auto" starts high and steps down by itself on a slow computer.
function Interface:set_quality(name)
	quality.auto(name == "Auto")
	quality.set(name == "Auto" and "high" or name:lower())
end

function Interface:choose_quality(name)
	self:set_quality(name)
	save.write("quality", name)
end

function Interface:choose_style(name)
	style.set(name)
	-- The usual one is not kept, so that a page around the game can choose.
	save.write("style", name == "Low poly" and "low poly" or nil)
end

local function mark(button, chosen)
	button:set("UiPanel", { border = chosen and 2 or 0 })
	button:set("UiText", { color = chosen and GOLD or WHITE })
	if button:get("UiIcon") then
		button:set("UiIcon", { color = chosen and GOLD or WHITE })
	end
end

-- Marks what is in use. A web page around the game can change it too.
function Interface:show_settings()
	local now = quality.is_auto() and "auto" or quality.get()
	if self.style == style.get() and self.quality == now then
		return
	end
	self.style, self.quality = style.get(), now
	mark(self.parts["Stylized"], self.style == "stylized")
	mark(self.parts["Low poly"], self.style == "low poly")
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
	-- The game is seen behind all of them, but darker behind large ones.
	local dark = { Home = 0, Paused = 0.45, Done = 0.3, Won = 0.45 }
	self.parts["Menu"]:set("UiPanel", { color = { 0, 0.005, 0.02, dark[name] or 0.8 } })
	self.parts["Banner"].visible = false
	self.parts["Status"].visible = name == "Paused"
	self.parts["Pause"].visible = false
	local over = self.fresh or self.won
	time.set_speed(over and 1 or 0)
	if name == "Home" then
		self:fill_home()
	elseif name == "Levels" then
		self:fill_levels()
	elseif name == "Paused" then
		self.parts["Paused level"].text = self:level_name()
	end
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
	-- Here and not while the slider moves.
	self:save_volume()
	self.screen = nil
	self.parts["Menu"].visible = false
	self.parts["Status"].visible = true
	self.parts["Pause"].visible = true
	ui.focus()
	time.set_speed(1)
	Game.playing = true
	Game.jump = false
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
	return "Level " .. Game.level .. ": " .. Game.levels[Game.level].name
end

function Interface:fill_home()
	local count, seconds = Game.finished()
	local help = "Five levels, lots of coins, and things that do not want you to have them."
	if count == #Game.levels then
		help = "All levels finished, in " .. Game.clock(seconds) .. ". Can you do it faster?"
	elseif count > 0 then
		help = count .. " of " .. #Game.levels .. " levels finished."
	end
	self.parts["Help"].text = help
	self.parts["Play"].text = count > 0 and count < #Game.levels and "Play level " .. Game.next_level() or "Play"
end

function Interface:fill_levels()
	for number, card in ipairs(self.cards) do
		local level, kept = Game.levels[number], Game.progress[number]
		local open = Game.is_open(number)
		card.entity.enabled = open
		card.entity:set("UiPanel", { border = kept.best and 2 or 0 })
		card.Name.text = level.name
		card.Lock.visible = not open
		card.Check.visible = kept.best ~= nil
		card.Best.text = kept.best and Game.clock(kept.best) or open and "No time yet" or "Finish level " .. number - 1
		card.Best.icon = open and "timer" or "lock-key"
		card.Best:set("UiText", { color = kept.best and WHITE or GRAY })
		card.Found.text = string.format("%d / %d", kept.coins, level.coins)
		card.Found.visible = open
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

	local tall = not input.touch() and 60 or high and 84 or 74
	for _, name in ipairs(BUTTONS) do
		local part = self.parts[name]
		part:set("UiElement", { size = { part:get("UiElement").size.x, tall } })
	end
	for _, name in ipairs({ "Back", "Pause", "Status" }) do
		self.parts[name]:set("UiPanel", { corner = tall / 2 })
	end

	-- Above what a web page around the game may show at the bottom.
	local up = high and -190 or -116
	self.parts["Stick"]:set("UiElement", { position = { 36, up } })
	self.parts["Jump"]:set("UiElement", { position = { -44, up } })

	-- The first menu: at the side, or at the bottom.
	self.parts["Home"]:set("UiElement", {
		anchor = high and "Bottom" or "Left",
		size = high and { 0, self.parts["Quit"].visible and 760 or 690 } or { 500, 0 },
		fill = high and { 1, 0 } or { 0, 1 },
	})
	self.parts["Choices"]:set("UiElement", {
		anchor = high and "Top" or "Center",
		size = { high and 560 or 388, 0 },
		position = { 0, high and 40 or 0 },
	})

	local list, count = self.parts["Cards"], #self.cards
	local wide = size.x >= 1200
	list:set("UiList", { direction = wide and "Right" or "Down", gap = wide and 18 or 14 })
	list:set("UiElement", { position = { 0, wide and 30 or 56 } })
	local width = wide and math.min((size.x - 80 - 18 * (count - 1)) / count, 270) or math.min(size.x - 40, 680)
	local height = wide and width * 0.5625 + 142 or math.min((size.y - 190) / count - 14, 200)
	local picture = wide and { width - 16, (width - 16) * 0.5625 } or { (height - 16) * 1.7778, height - 16 }
	local left = wide and 22 or picture[1] + 30
	local top = wide and picture[2] + 22 or height * 0.5 - (height > 180 and 62 or 40)
	for _, card in ipairs(self.cards) do
		card.entity:set("UiElement", { size = { width, height } })
		card.Picture:set("UiElement", { size = picture })
		card.Name:set("UiElement", { position = { left, top } })
		card.Best:set("UiElement", { position = { left, top + (wide and 46 or 48) } })
		local beside = { position = { left + 210, top + 48 } }
		card.Found:set("UiElement", (wide or height > 180) and { position = { left, top + 86 } } or beside)
	end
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
	self.parts["Banner"].visible = false
	ui.focus()
	time.set_speed(1)
	local fade = self.parts["Fade"]
	fade.visible = true
	self:tween(self.fade_time, function(part)
		fade.opacity = part
	end, {
		done = function()
			self.parts["Menu"].visible = false
			self.parts["Status"].visible = false
			self.parts["Pause"].visible = false
			Game.level, Game.wanted = number, nil
			Game.coins_left = 0
			self.coins, self.seconds = 0, 0
			self.won, self.fresh = false, true
			scene.load(Game.levels[number].scene)
			-- The old scene is still there for the rest of this frame.
			self:after(0.1, function()
				self.leaving = false
				if home then
					Game.started = false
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
	Game.started = true
	self.fresh = false
	self:close()
	-- What this level is about.
	local banner = self.parts["Banner"]
	self.parts["Banner level"].text = self:level_name()
	self.parts["Banner level"].icon = Game.levels[Game.level].icon
	self.parts["Banner hint"].text = Game.levels[Game.level].hint
	banner.visible = true
	self.banner = 5
end

function Interface:play(number)
	if self.fresh and number == Game.level then
		self:begin()
	else
		self:go(number)
	end
end

-- Called by the camera after the party.
function Interface:win()
	self.won = true
	local record, before = Game.keep_round(Game.level, self.coins, self.seconds)
	local count, seconds = Game.finished()
	self.ready = time.now() + 0.4
	if Game.level == #Game.levels then
		local help = "The last coin is yours, after " .. Game.clock(self.seconds) .. " on the volcano."
		if count == #Game.levels then
			help = help .. " All five levels take you " .. Game.clock(seconds) .. "."
		end
		self.parts["Won help"].text = help
		for number, level in ipairs(Game.progress) do
			self.parts["Time " .. number].text = level.best and Game.clock(level.best) or "-"
		end
		self:open("Won")
		return
	end
	self.parts["Done title"].text = "Level " .. Game.level .. " done!"
	local help = "Your first time here. Can you do it faster?"
	if record and before then
		help = Game.clock(before) .. " was your best time until now."
	elseif before then
		help = "Not your fastest round, but all the coins are yours."
	end
	self.parts["Done help"].text = help
	self.parts["Done time"].text = Game.clock(self.seconds)
	self.parts["Done best"].text = Game.clock(Game.progress[Game.level].best)
	self.parts["Done record"].visible = record and before ~= nil
	self.parts["Next"].text = "Level " .. Game.level + 1
	self:open("Done")
end

-- Coins of a round that was not finished count too, but not its time.
function Interface:leave()
	if not self.fresh and not self.won then
		Game.keep_round(Game.level, self.coins - Game.coins_left, nil)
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

-- The stick and the button for fingers.
function Interface:touch()
	local shown = input.touch() and Game.playing
	self.parts["Stick"].visible = shown
	self.parts["Jump"].visible = shown
	-- On a phone there are buttons on the screen instead of keys.
	self.parts["Keys"].visible = not input.touch()
	Game.steer = vec()
	if not shown then
		self.jumping = false
		return
	end
	local at = self.parts["Stick"].held_at
	if at then
		-- The knob stays inside of the ring.
		Game.steer = (at * 1.5):limited(1)
	end
	local knob = Game.steer * 62
	self.parts["Knob"]:set("UiElement", { position = { knob.x, -knob.y } })
	local held = self.parts["Jump"].held
	Game.jump = Game.jump or (held and not self.jumping)
	if not held then
		Game.jump = false
	end
	self.jumping = held
end

function Interface:update(dt)
	if self.spare then
		return
	end
	self:watch_keys()
	self:touch()
	self:show_settings()
	if self.screen then
		self:arrange()
	end
	if Game.playing then
		self.seconds = self.seconds + dt
	end
	self.coins = math.max(self.coins, Game.coins_left)
	self.parts["Coins"].text = (self.coins - Game.coins_left) .. " / " .. self.coins
	self.parts["Time"].text = Game.clock(self.seconds)
	if self.banner then
		self.banner = self.banner - dt
		self.parts["Banner"].opacity = math.min(self.banner, (5 - self.banner) * 4, 1)
		if self.banner <= 0 then
			self.banner = nil
			self.parts["Banner"].visible = false
		elseif Game.playing then
			self.parts["Banner"].visible = true
		end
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

function Interface:on_click(button)
	if self.leaving or time.now() < self.ready then
		return
	end
	audio.play("click")
	local name = button.name
	if name == "Pause" then
		-- Not during the party after the last coin.
		if Game.playing then
			self:open("Paused")
		end
	elseif name == "Play" then
		self:play(Game.next_level())
	elseif name == "Go on" then
		self:close()
	elseif name == "Next" then
		self:go(Game.level + 1)
	elseif name == "Again" or name == "Start again" then
		self:leave()
		self:go(Game.level)
	elseif name == "Main menu" or name == "Home button" then
		self:leave()
		self:go(Game.level, true)
	elseif name == "Choose level" or name == "Other level" or name == "Done levels" or name == "All levels" then
		self:leave()
		self:open("Levels", self.screen)
	elseif name == "Options" or name == "Pause settings" then
		self:open("Settings", self.screen)
	elseif name == "Back" then
		self:back()
	elseif name == "Quit" then
		self:save_volume()
		quit()
	elseif name == "Stylized" or name == "Low poly" then
		self:choose_style(name)
	elseif name:find("^Level %d") then
		self:play(tonumber(name:match("%d+")))
	else
		for _, choice in ipairs(QUALITY) do
			if name == choice then
				self:choose_quality(choice)
			end
		end
	end
end

function Interface:on_change(bar, value)
	set_volume(bar.name, value)
	self:show_volume()
end

return Interface
