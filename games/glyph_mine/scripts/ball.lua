local Game = require("game")

-- A spiked ball that rolls when it sees the hero in its lane, until rock stops
-- it. On its way it breaks crates and crabs. Afterwards it goes back.
local Ball = {
	upright = false, -- it rolls up and down instead of from side to side
	speed = 9, -- the fastest it gets, in meters per second
	warning = 0.55, -- seconds between seeing the hero and rolling
	sight = 20, -- meters
}

local LANE = 1.15 -- the hero is in the lane this far from its middle
local SIZE = 0.85 -- from its middle to its rim
local TOUCH = 1.1

function Ball:start()
	self.figure, self.mark = self.entity.children[1], self.entity.children[2]
	self.home = self.entity.position
	self.axis = self.upright and vec(0, 1) or vec(1, 0)
	self.rolled = 0
	self:change("rest")
end

function Ball:change(state)
	self.state = state
	self.time = 0
	self.mark.scale = state == "warn" and vec(4, 4, 1) or vec()
end

-- 1 or -1 if the hero is in the lane on that side, and nothing is in between.
function Ball:sees(hero)
	local far = hero.position - self.entity.position
	local along, beside = far.x, far.y
	if self.upright then
		along, beside = far.y, far.x
	end
	if math.abs(beside) > LANE or math.abs(along) > self.sight or math.abs(along) < 0.4 then
		return nil
	end
	local side = along > 0 and 1 or -1
	local free = Game.free(self.entity.position, self.axis * side, self.sight)
	return free > math.abs(along) - 0.5 and free > SIZE + 0.4 and side or nil
end

function Ball:update(dt)
	local hero, script = Game.hero()
	if not hero or not Game.runs() then
		return
	end
	self.time = self.time + dt
	self[self.state](self, dt, hero, script)
	self.figure.picture = math.floor(self.rolled * 2.2) % 4
end

function Ball:look(hero)
	local side = self:sees(hero)
	if side then
		self.side = side
		audio.play("wake", { variation = 0.05 })
		self:change("warn")
	end
	return side
end

function Ball:rest(_, hero)
	if self:look(hero) or self.time < 1 then
		return
	end
	if self.entity.position:distance(self.home) > 0.05 then
		self:change("back")
	end
end

function Ball:warn()
	self.figure.position = vec(math.sin(self.time * 60) * 0.07, -0.85)
	if self.time > self.warning then
		self.figure.position = vec(0, -0.85)
		self.now = 2
		self:change("roll")
	end
end

function Ball:go(way, far)
	self.entity.position = Game.layer(self.entity.position + way * far)
	self.rolled = self.rolled + far
end

function Ball:roll(dt, hero, script)
	self.now = math.min(self.now + dt * 11, self.speed)
	local way = self.axis * self.side
	local place = self.entity.position
	self:crush(place, way)
	local free, object = Game.free(place, way, 3)
	local far = self.now * dt
	if object and object.name ~= "Crate" and free < SIZE + far then
		self:go(way, math.max(free - SIZE, 0))
		audio.play("crash")
		spawn("burst_dust", self.entity.position + way * SIZE + vec(0, 0, 1))
		find("Camera"):script("camera"):shake(0.22)
		self:change("rest")
		return
	end
	self:go(way, far)
	if hero.position:distance(vec(place.x, place.y)) < TOUCH then
		-- To the side, out of its way.
		local off = hero.position - place
		script:hurt(hero.position - (self.upright and vec(off.x, 0.1) or vec(0.1, off.y)))
	end
end

function Ball:crush(place, way)
	local ahead = vec(place.x, place.y) + way * SIZE
	for _, crate in ipairs(find_all("Crate")) do
		local at = crate.position
		if ahead:distance(vec(at.x, at.y + 0.5)) < 1.1 then
			spawn("burst_wood", vec(at.x, at.y + 0.6, 1))
			audio.play("wood", { variation = 0.1 })
			crate:destroy()
		end
	end
	for _, crab in ipairs(find_all("Crab")) do
		local at = crab.position
		if ahead:distance(vec(at.x, at.y)) < 1.1 then
			crab:script("crab"):crush()
		end
	end
end

function Ball:back(dt, hero)
	if self:look(hero) then
		return
	end
	local way = self.home - self.entity.position
	way.z = 0
	local far = math.min(way:length(), dt * 3)
	-- Not over the hero.
	local ahead = self.entity.position + way:normalized() * SIZE
	if hero.position:distance(vec(ahead.x, ahead.y)) < 0.9 then
		return
	end
	self:go(way:normalized(), far)
	if way:length() < 0.02 then
		self.entity.position = self.home
		self:change("rest")
	end
end

return Ball
