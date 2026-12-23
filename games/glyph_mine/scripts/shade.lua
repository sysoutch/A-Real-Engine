local Game = require("game")

-- Drifts through rock towards the hero, but not into the light of a fire. If a
-- fire starts next to it, it is gone.
local Shade = {
	speed = 2.3, -- meters per second
	sight = 7.5, -- how close the hero wakes it
	tired = 2.2, -- seconds in which it lets go after it hurt somebody
}

function Shade:start()
	self.figure = self.entity.children[1]
	self.home = self.entity.position
	self.time = math.random() * 9
	self.rests = 0
	self.move = vec()
end

-- Where it wants to go, as a vector.
function Shade:want(hero, place)
	local way = hero.position - place
	way.z = 0
	if self.rests > 0 then
		return way * -1
	end
	if way:length() > self.sight * (self.awake and 1.3 or 1) then
		self.awake = false
		way = self.home - place
		way.z = 0
		return way:length() > 0.3 and way or vec()
	end
	if not self.awake then
		self.awake = true
		audio.play("shade", { variation = 0.1 })
	end
	return way
end

function Shade:update(dt)
	self.time = self.time + dt
	self.figure.picture = math.floor(self.time * 5) % 4
	self.figure.position = vec(0, -0.5 + math.sin(self.time * 2.2) * 0.12)
	local hero, script = Game.hero()
	if not hero or not Game.runs() then
		return
	end
	local entity = self.entity
	local place = entity.position
	self.rests = self.rests - dt
	local want = self:want(hero, place):limited(1) * (self.rests > 0 and self.speed * 0.6 or self.speed)
	self.move = self.move:lerp(want, 1 - math.exp(-dt * 4))
	local flat = vec(place.x, place.y)
	local fire = Game.in_firelight(flat)
	if fire and flat:distance(fire.place) < fire.radius - 0.7 then
		self:vanish()
		return
	end
	flat = flat + vec(self.move.x, self.move.y) * dt
	fire = Game.in_firelight(flat)
	if fire then
		-- Along the edge of the light.
		flat = fire.place + (flat - fire.place):normalized() * fire.radius
	end
	entity.position = Game.layer(flat)
	if self.rests <= 0 and hero.position:distance(flat) < 0.95 then
		script:hurt(place)
		self.rests = self.tired
	end
end

function Shade:vanish()
	audio.play("gone")
	spawn("burst_shade", self.entity.position + vec(0, 0.6, 1))
	self.entity:destroy()
end

return Shade
