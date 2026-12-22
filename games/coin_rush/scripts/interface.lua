local Game = require("game")

-- Belongs to the object that everything on the screen is inside of, so it hears
-- about all buttons.
local Interface = {}

function Interface:start()
	find("Volume").value = Game.volume
	-- A page in a browser cannot end itself.
	find("Quit").visible = platform() ~= "web"
	if Game.started then
		self:close()
	else
		self:open("Coin rush", "Play")
	end
end

function Interface:open(title, button)
	find("Title").text = title
	find("Play").text = button
	find("Menu").visible = true
	find("Pause").visible = false
	time.set_speed(0)
end

function Interface:close()
	find("Menu").visible = false
	find("Pause").visible = true
	time.set_speed(1)
end

-- Called by the camera after the fireworks.
function Interface:win()
	self.won = true
	self:open("You win!", "Play again")
end

function Interface:update()
	find("Coins").text = "Coins left: " .. Game.coins_left
	if input.key_pressed("escape") or input.pad_pressed("start") then
		if not find("Menu").visible then
			self:open("Paused", "Go on")
		elseif Game.started and not self.won then
			self:close()
		end
	end
end

function Interface:on_click(button)
	audio.play("click")
	if button.name == "Pause" then
		self:open("Paused", "Go on")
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
	find("Volume label").icon = icon
	Game.volume = value
	audio.set_volume("effects", value)
	audio.set_volume("interface", value)
end

return Interface
