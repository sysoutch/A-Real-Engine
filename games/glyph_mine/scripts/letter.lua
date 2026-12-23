-- A letter that was just found: it grows, rises and fades.
local Letter = {
	seconds = 1.3,
	rise = 1.6, -- meters
}

function Letter:start()
	local home = self.entity.position
	self:tween(self.seconds, function(part)
		local size = 2 + math.min(part * 5, 1) * 2.4
		self.entity.position = home + vec(0, self.rise * part)
		self.entity.scale = vec(size, size, 1) * (part > 0.75 and (1 - part) * 4 or 1)
	end, {
		ease = "out",
		done = function()
			self.entity:destroy()
		end,
	})
end

return Letter
