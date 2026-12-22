-- A text that says how many crates stand on a mark, and when all do.
local Puzzle = {
	two_d = false, -- squares lie on X and Y instead of X and Z
	done = "Solved! Press R or tap here to play again",
}

local function on_a_mark(crate, marks, two_d)
	for _, mark in ipairs(marks) do
		local apart = crate.position - mark.position
		-- Marks lie below the crates.
		if two_d then
			apart.z = 0
		else
			apart.y = 0
		end
		if apart:length() < 0.2 then
			return true
		end
	end
	return false
end

function Puzzle:update()
	local crates, marks = find_all("Crate"), find_all("Mark")
	local placed = 0
	for _, crate in ipairs(crates) do
		if on_a_mark(crate, marks, self.two_d) then
			placed = placed + 1
		end
	end
	self.solved = placed == #crates
	self.entity.text = self.solved and self.done or ("In place: " .. placed .. " of " .. #crates)
	if input.key_pressed("r") or input.pad_pressed("start") then
		scene.restart()
	end
end

function Puzzle:on_click()
	scene.restart()
end

return Puzzle
