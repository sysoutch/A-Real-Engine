local Game = require("game")

-- Belongs to the object that everything on the screen is inside of, so it hears
-- about all buttons.
local Interface = {}

local HELP = "Collect all coins, and do not let the spiky ball catch you."

local function clock(seconds)
	return string.format("%d:%02d", math.floor(seconds / 60), math.floor(seconds % 60))
end

local function set_volume(value)
	Game.volume = value
	audio.set_volume("effects", value)
	audio.set_volume("interface", value)
end

function Interface:start()
	self.coins = 0
	self.seconds = 0
	Game.best = save.read("best")
	set_volume(save.read("volume") or 1)
	find("Volume").value = Game.volume
	-- A page in a browser cannot end itself.
	find("Quit").visible = platform() ~= "web"
	-- On a phone there are buttons on the screen instead of keys.
	find("Keys").visible = not input.touch()
	if Game.started then
		self:close()
	else
		local help = HELP
		if Game.best then
			help = help .. " Your fastest round took " .. clock(Game.best) .. "."
		end
		self:open("Coin rush", help, "Play")
	end
end

-- Marks the style in use. A web page around the game can change it too.
function Interface:show_style()
	if self.style ~= style.get() then
		self.style = style.get()
		find("Stylized"):set("UiPanel", { border = self.style == "stylized" and 2 or 0 })
		find("Low poly"):set("UiPanel", { border = self.style == "low poly" and 2 or 0 })
	end
end

function Interface:open(title, help, button)
	Game.playing = false
	find("Title").text = title
	find("Help").text = help
	find("Play").text = button
	find("Menu").visible = true
	find("Status").visible = Game.started
	find("Pause").visible = false
	-- Before and after a round, the world goes on behind the menu.
	local paused = Game.started and not self.won
	time.set_speed(paused and 0 or 1)
end

function Interface:close()
	-- Here and not while the slider moves.
	save.write("volume", Game.volume)
	Game.playing = true
	find("Menu").visible = false
	find("Status").visible = true
	find("Pause").visible = true
	time.set_speed(1)
end

-- Called by the camera after the party.
function Interface:win()
	self.won = true
	local best = Game.best
	local help = "All coins in " .. clock(self.seconds) .. "."
	if not best then
		help = help .. " Can you do it faster?"
	elseif self.seconds < best then
		help = help .. " That is your fastest round!"
	else
		help = help .. " Your fastest round took " .. clock(best) .. "."
	end
	Game.best = math.min(best or self.seconds, self.seconds)
	save.write("best", Game.best)
	self:open("You win!", help, "Play again")
end

function Interface:update(dt)
	self:show_style()
	if Game.playing then
		self.seconds = self.seconds + dt
	end
	self.coins = math.max(self.coins, Game.coins_left)
	find("Coins").text = (self.coins - Game.coins_left) .. " / " .. self.coins
	find("Time").text = clock(self.seconds)
	if input.key_pressed("escape") or input.pad_pressed("start") then
		if Game.playing then
			self:open("Paused", HELP, "Go on")
		elseif Game.started and find("Menu").visible and not self.won then
			self:close()
		end
	end
end

function Interface:on_click(button)
	audio.play("click")
	if button.name == "Pause" then
		-- Not during the party after the last coin.
		if Game.playing then
			self:open("Paused", HELP, "Go on")
		end
	elseif button.name == "Stylized" or button.name == "Low poly" then
		style.set(button.name)
	elseif button.name == "Quit" then
		quit()
	elseif self.won then
		scene.restart()
	else
		Game.started = true
		self:close()
	end
end

function Interface:on_change(bar, value)
	local icon = value == 0 and "speaker-x" or value < 0.5 and "speaker-low" or "speaker-high"
	find("Volume icon").icon = icon
	set_volume(value)
end

return Interface
