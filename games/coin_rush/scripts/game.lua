-- What all scripts of the game share.
local Game = {
	coins_left = 0,
	started = false, -- the first menu was left
	playing = false, -- no menu is open, and not all coins are collected
	volume = 1,
	best = nil, -- seconds of the fastest round
}

return Game
