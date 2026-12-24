-- Which crystals were found.
local Game = { found = {}, all = 5 }

function Game.count()
	local count = 0
	for _ in pairs(Game.found) do
		count = count + 1
	end
	return count
end

function Game.start_again()
	Game.found = {}
	melt.reset()
end

return Game
