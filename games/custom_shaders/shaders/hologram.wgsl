// A hologram: lines that move, a bright rim, and parts that jump aside now and then.
// The material needs "See-through: Glass".

value tint: color = #35e6ff;
value lines: f32 = 60.0 in 10.0..200.0;  // How many lines there are per meter
value jumps: f32 = 0.06 in 0.0..0.3;     // How far parts jump, in meters
value bright: f32 = 1.0 in 0.0..4.0;

fn surface(at: Place, look: Look) -> Look {
    var out = look;
    let rim = pow(1.0 - abs(dot(at.normal, at.view)), 1.6);
    let height = at.world.y;
    let line = 0.5 + 0.5 * sin((height * lines - at.time * 5.0) * 6.283);
    // A brighter band that wanders up.
    let band = pow(1.0 - abs(fract(height * 0.45 - at.time * 0.22) * 2.0 - 1.0), 10.0);
    let flicker = 0.88 + 0.12 * step(0.25, hash2(vec2(floor(at.time * 14.0), 3.0)));
    let power = (0.34 + rim * 1.5 + band * 0.9) * mix(0.45, 1.0, line) * flicker;
    out.color = vec3(0.0);
    out.roughness = 1.0;
    out.glow = tint.rgb * power * bright * 2.6;
    out.alpha = clamp(power * 0.8 + 0.08, 0.0, 0.9);
    return out;
}

fn vertex(point: Point) -> Point {
    var out = point;
    let moment = floor(point.time * 9.0);
    let strip = floor(point.position.y * 7.0);
    // Quiet most of the time.
    let on = step(0.8, hash2(vec2(moment, 1.0))) * step(0.6, hash2(vec2(strip, moment)));
    out.position.x += (hash2(vec2(moment, strip + 9.0)) - 0.5) * 2.0 * jumps * on;
    return out;
}
