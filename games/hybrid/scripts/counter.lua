-- A text that counts what is left of something, such as coins or targets.
-- When nothing is left, R or a tap on the text starts the scene again.
local Counter = {
	count = "Coin", -- the name of the objects
	label = "Coins left",
	done = "All collected! Press R or tap here to play again",
}

function Counter:update()
	self.left = #find_all(self.count)
	if self.left > 0 then
		self.entity.text = self.label .. ": " .. self.left
		return
	end
	self.entity.text = self.done
	if input.key_pressed("r") or input.pad_pressed("start") then
		scene.restart()
	end
end

function Counter:on_click()
	if self.left == 0 then
		scene.restart()
	end
end

return Counter
