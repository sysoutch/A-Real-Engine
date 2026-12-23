-- What all scripts of the game share. It stays while the scenes change.
local Game = {
	playing = false, -- no menu is open, and the level is not over
	watching = false, -- the camera shows something, and everything waits
	steer = vec(), -- where the stick on a touch screen points
	level = 1, -- the one that is shown
	hearts = 3,
	seconds = 0,
	found = {}, -- which letters of the word the hero has
	fires = {}, -- the places in the light of a fire: `place` and `radius`
	progress = {}, -- for each level: `best` in seconds, and `letters`
	sound = 1,
	music = 0.6,
}

Game.most_hearts = 3
-- Shades stay this far away from a fire.
Game.firelight = 3.6

-- Every gem holds a letter of the level's word, so it has as many letters as
-- there are gems and chests on its map. The builder checks that.
Game.levels = {
	{
		scene = "first_shaft",
		name = "First shaft",
		word = "TUNNEL",
		hint = "Every gem holds a letter. The whole word opens the door.",
	},
	{
		scene = "lights_out",
		name = "Lights out",
		word = "LANTERN",
		hint = "Shades fear fire. Touch a bowl to light it.",
	},
	{
		scene = "rolling_stones",
		name = "Rolling stones",
		word = "BOULDER",
		hint = "The ball rolls when it sees you. Step aside, and let it break the crates.",
	},
}

-- The colors of the letters, one after the other.
Game.colors = {
	{ 1, 0.07, 0.13, 1 },
	{ 1, 0.42, 0.03, 1 },
	{ 1, 0.86, 0.12, 1 },
	{ 0.10, 1, 0.33, 1 },
	{ 0.06, 0.86, 1, 1 },
	{ 0.18, 0.33, 1, 1 },
	{ 0.71, 0.18, 1, 1 },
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

-- Before a level is loaded.
function Game.reset(number)
	Game.level = number
	Game.hearts = Game.most_hearts
	Game.seconds = 0
	Game.found = {}
	Game.fires = {}
	Game.watching = false
end

function Game.runs()
	return Game.playing and not Game.watching
end

------------------------------------------------------------------- the word

function Game.word()
	return Game.levels[Game.level].word
end

function Game.letter(index)
	return Game.word():sub(index, index)
end

function Game.count()
	local count = 0
	for index = 1, #Game.word() do
		count = count + (Game.found[index] and 1 or 0)
	end
	return count
end

function Game.complete()
	return Game.count() == #Game.word()
end

-- The word with a line for each letter that is missing, and which color each
-- place has: the number of the letter, or 0.
function Game.spelled()
	local text, colors = {}, {}
	for index = 1, #Game.word() do
		text[index] = Game.found[index] and Game.letter(index) or "_"
		colors[index] = Game.found[index] and tostring(index) or "0"
	end
	return table.concat(text, " "), table.concat(colors, " ")
end

function Game.palette()
	local palette = { { 0.30, 0.26, 0.20, 1 } }
	for index, color in ipairs(Game.colors) do
		palette[index + 1] = color
	end
	return palette
end

-- The hero has a letter now. It flies up from where it was, and `heart` says
-- that there was one too.
function Game.collect(index, place, heart)
	Game.found[index] = true
	-- Both read this when they start.
	Game.picked = {
		letter = Game.letter(index),
		color = Game.colors[index],
		says = Game.count() .. " / " .. #Game.word(),
		heart = heart,
	}
	spawn("burst_gem", place)
	spawn("letter", place + vec(0, 1.6, 1))
	audio.play("gem", { pitch = 0.85 + Game.count() * 0.06 })
end

------------------------------------------------------------------- the world

-- What is lower on the screen is in front.
function Game.layer(place)
	return vec(place.x, place.y, -0.01 * place.y)
end

function Game.in_firelight(place)
	for _, fire in ipairs(Game.fires) do
		if place:distance(fire.place) < fire.radius then
			return fire
		end
	end
	return nil
end

function Game.hero()
	local hero = find("Hero")
	return hero, hero and hero:script("hero")
end

-- How far it is to the first rock or crate. The hero does not count.
function Game.free(place, way, far)
	local hit = physics.raycast(vec(place.x, place.y, 0), way, far, find("Hero"))
	return hit and hit.distance or far, hit and hit.object
end

---------------------------------------------------------------------- progress

function Game.load_progress()
	Game.progress = save.read("levels") or {}
	for number in ipairs(Game.levels) do
		Game.progress[number] = Game.progress[number] or { letters = 0 }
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

-- Keeps how far a round went, and its time if the hero got out. Says whether
-- that is a new best time, and gives the one before.
function Game.keep_round(won)
	local kept = Game.progress[Game.level]
	local before = kept.best
	kept.letters = math.max(kept.letters, Game.count())
	if won and (not before or Game.seconds < before) then
		kept.best = Game.seconds
	end
	save.write("levels", Game.progress)
	return kept.best ~= before, before
end

function Game.clock(seconds)
	return string.format("%d:%02d", math.floor(seconds / 60), math.floor(seconds % 60))
end

return Game
