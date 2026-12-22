-- What the player wants, from the keyboard, a gamepad, or the buttons on a
-- touch screen. touch.lua fills in `held` and `tapped` with the names of those
-- buttons.
local Controls = { held = {}, tapped = {} }

-- X is right, Y is up or forward. The length is at most 1.
function Controls.move()
	local held = Controls.held
	local way = input.direction()
	local x = way.x + (held.Right and 1 or 0) - (held.Left and 1 or 0)
	local y = way.y + (held.Up and 1 or 0) - (held.Down and 1 or 0)
	return vec(x, y, 0):limited(1)
end

-- True in the frame in which the player asks for a jump.
function Controls.jump()
	return input.key_pressed("space") or input.pad_pressed("a") or Controls.tapped.Jump == true
end

-- True while the player shoots. A finger on the game counts, one on a button
-- does not.
function Controls.fire()
	return (input.mouse("left") and not ui.hovered()) or input.pad("right trigger")
end

return Controls
