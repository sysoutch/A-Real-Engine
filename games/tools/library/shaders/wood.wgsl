// Planed wood. The grain runs along X, on every side.

value light: color = #b98a56;
value dark: color = #6d4526;
value size: f32 = 16.0 in 2.0..40.0;      // Rings per meter
value polish: f32 = 0.35 in 0.0..1.0;

fn surface(at: Place, look: Look) -> Look {
    var out = look;
    let long = at.world.x * 0.35;
    let across = vec2(at.world.y, at.world.z);
    let wobble = noise(vec2(long * 2.0, across.x + across.y)) * 0.35;
    let ring = length(across + vec2(0.31, 0.17)) * size + wobble * size * 0.35;
    let grain = smoothstep(0.1, 0.9, abs(fract(ring) * 2.0 - 1.0));
    let fibre = noise(vec2(at.world.x * 3.0, (across.x + across.y * 1.3) * 160.0));
    out.color = mix(dark.rgb, light.rgb, 0.25 + 0.6 * grain) * (0.82 + 0.26 * fibre);
    out.roughness = mix(0.95, 0.25, polish) + 0.08 * fibre;
    return out;
}
