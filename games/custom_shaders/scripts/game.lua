-- A click on a glass drinks from it. Everywhere else it leaves a bullet hole.
local Game = {
	most = 80, -- so many holes stay
}

function Game:start()
	self.holes = {}
	self.home = self.entity.position
end

function Game:shoot()
	local ray = camera.ray()
	if not ray then return end
	local hit = physics.raycast(ray.origin, ray.direction, 100)
	if not hit then return end
	if hit.object.name:find("^Glass") then
		hit.object:script("drink"):drink()
		audio.play("click", { volume = 0.5 })
		return
	end
	-- The plane of a hole looks up. Turned like this, it looks away from the wall.
	local n = hit.normal
	local turn = vec(math.deg(math.acos(math.max(-1, math.min(1, n.y)))), math.deg(math.atan(n.x, n.z)), 0)
	table.insert(self.holes, spawn("bullet_hole", hit.point, turn))
	if #self.holes > self.most then
		table.remove(self.holes, 1):destroy()
	end
	audio.play("hit", { volume = 0.4, variation = 0.2 })
end

function Game:update()
	if input.mouse_pressed("left") then
		self:shoot()
	end
	-- Moves a little, so that one sees how the glass bends the things behind it.
	local t = time.now()
	self.entity.position = self.home + vec(math.sin(t * 0.35) * 0.7, math.sin(t * 0.27) * 0.12, 0)
	self.entity:look_at(vec(0, 1.85, 0))
end

return Game
