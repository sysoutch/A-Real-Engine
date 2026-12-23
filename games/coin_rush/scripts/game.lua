-- What all scripts of the game share. It stays while the scenes change.
local Game = {
	coins_left = 0,
	started = false, -- the first menu was left
	playing = false, -- no menu is open, and not all coins are collected
	steer = vec(), -- where the stick on a touch screen points
	jump = false, -- the jump button on a touch screen was just pressed
	volume = 1, -- of the sounds
	music = 0.6,
	level = 1, -- the one that is shown
	wanted = nil, -- a level to start as soon as there is an interface
	progress = {}, -- for each level: `best` in seconds, and the most `coins`
}

-- To add a level, make a scene with a Player, a Camera and coins, and name it
-- here. `scene` is the name of its file.
Game.levels = {
	{
		scene = "main",
		name = "Meadow",
		icon = "plant",
		hint = "Collect all coins, and keep away from the spiky ball.",
		coins = 8,
	},
	{
		scene = "stepping_stones",
		name = "Stepping stones",
		icon = "waves",
		hint = "The stones in the water sink when you stand on them. Keep moving!",
		coins = 10,
	},
	{
		scene = "thin_ice",
		name = "Thin ice",
		icon = "snowflake",
		hint = "The ice is slippery. Watch out for its holes, and jump over the rolling balls.",
		coins = 10,
	},
	{
		scene = "night_watch",
		name = "Night watch",
		icon = "moon-stars",
		hint = "The balls are asleep. They wake up when you come close, and lose you when you run.",
		coins = 12,
	},
	{
		scene = "volcano",
		name = "Volcano",
		icon = "fire",
		hint = "Where smoke rises, fire follows. Light the bowl at the top, and you start again from there.",
		coins = 14,
	},
}

-- The number of the level that is shown, from the name of the scene.
function Game.find_level()
	for number, level in ipairs(Game.levels) do
		if scene.name():find(level.scene, 1, true) then
			return number
		end
	end
	return 1
end

function Game.load_progress()
	Game.progress = save.read("levels") or {}
	for number in ipairs(Game.levels) do
		Game.progress[number] = Game.progress[number] or { coins = 0 }
	end
	-- The game had one level at first, and kept only its best time.
	local first, old = Game.progress[1], save.read("best")
	if old and (not first.best or old < first.best) then
		Game.progress[1] = { best = old, coins = Game.levels[1].coins }
	end
end

function Game.is_open(number)
	return number == 1 or Game.progress[number - 1].best ~= nil
end

-- How many levels were finished, and how long the best rounds took together.
function Game.finished()
	local count, seconds = 0, 0
	for _, level in ipairs(Game.progress) do
		if level.best then
			count = count + 1
			seconds = seconds + level.best
		end
	end
	return count, seconds
end

-- The level to go on with: the first one that is not finished.
function Game.next_level()
	for number, level in ipairs(Game.progress) do
		if not level.best then
			return number
		end
	end
	return 1
end

-- Keeps the coins of a round, and its time if all of them were found. Says
-- whether that is a new best time, and gives the one before.
function Game.keep_round(number, coins, seconds)
	local kept = Game.progress[number]
	local before = kept.best
	kept.coins = math.max(kept.coins, coins)
	if seconds and (not before or seconds < before) then
		kept.best = seconds
	end
	save.write("levels", Game.progress)
	return kept.best ~= before, before
end

function Game.clock(seconds)
	return string.format("%d:%02d", math.floor(seconds / 60), math.floor(seconds % 60))
end

-- Whether a ball touches the player, who is one meter wide and two high.
function Game.touches(player, place, radius)
	local way = player.position - place
	local above = math.max(math.abs(way.y) - 0.5, 0)
	return vec(way.x, above, way.z):length() < radius + 0.45
end

return Game
