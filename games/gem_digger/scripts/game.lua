-- What was found, and what is kept for the next time.
local Game = { found = {}, changed = false, idle = 0 }

function Game.count()
	local count = 0
	for _ in pairs(Game.found) do
		count = count + 1
	end
	return count
end

function Game.load()
	Game.found = {}
	for _, number in ipairs(save.read("found") or {}) do
		Game.found[number] = true
	end
	local dug = save.read("dug")
	if dug then
		terrain.restore(dug)
	end
	Game.loaded = true
end

local function write()
	Game.changed = false
	save.write("dug", terrain.changes())
	local found = {}
	for number in pairs(Game.found) do
		found[#found + 1] = number
	end
	save.write("found", found)
end

-- Writing takes a moment, so it waits until the player rests.
function Game.keep(dt, busy)
	Game.idle = busy and 0 or Game.idle + dt
	if Game.changed and Game.idle > 1.5 then
		write()
	end
end

function Game.collect(number)
	Game.found[number] = true
	Game.changed = true
end

function Game.start_again()
	terrain.reset()
	Game.found = {}
	write()
end

return Game
