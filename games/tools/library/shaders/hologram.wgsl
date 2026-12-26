// A thing of light, with lines that run over it. The material needs
// "See-through: Glass".

value light: color = #35d6ff;
value lines: f32 = 34.0 in 4.0..120.0;   // Per meter
value speed: f32 = 0.35 in 0.0..2.0;
value strength: f32 = 1.4 in 0.0..5.0;

fn surface(at: Place, look: Look) -> Look {
    var out = look;
    let rim = pow(1.0 - abs(dot(at.normal, at.view)), 2.0);
    let line = 0.5 + 0.5 * sin((at.world.y + at.time * speed * 0.2) * lines * 6.283);
    // A brighter band that wanders up now and then.
    let band = smoothstep(0.93, 1.0, 1.0 - abs(fract(at.world.y * 0.5 - at.time * speed) - 0.5));
    let blink = 0.92 + 0.08 * noise(vec2(at.time * 14.0, at.origin.x));
    let bright = (0.18 + rim * 1.1 + line * 0.3 + band * 0.7) * blink;
    out.color = vec3(0.0);
    out.glow = light.rgb * bright * strength;
    out.alpha = clamp(bright * 0.7, 0.0, 0.95);
    return out;
}
