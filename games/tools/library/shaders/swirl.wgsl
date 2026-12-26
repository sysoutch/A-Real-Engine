// Light that turns towards a middle, for a round portal. The material needs
// "See-through: Glass".

value inside: color = #8ff2ff;
value outside: color = #3a2bff;
value speed: f32 = 0.5 in 0.0..3.0;
value strength: f32 = 1.8 in 0.0..5.0;

fn surface(at: Place, look: Look) -> Look {
    var out = look;
    // The mesh is a flat cylinder that is one wide.
    let place = at.local.xz * 2.0;
    let far = length(place);
    let angle = atan2(place.y, place.x) + far * 5.0 - at.time * speed;
    let round = vec2(cos(angle), sin(angle)) * (1.5 + far);
    let cloud = fbm(round * 1.6 + vec2(at.time * 0.1, 0.0));
    let arms = 0.5 + 0.5 * sin(angle * 3.0 + cloud * 5.0);
    let edge = smoothstep(1.0, 0.86, far);
    let bright = (0.25 + arms * cloud * 1.3 + pow(1.0 - far, 2.0) * 0.8) * edge;
    out.color = vec3(0.0);
    out.glow = mix(inside.rgb, outside.rgb, clamp(far * 1.1, 0.0, 1.0)) * bright * strength;
    out.alpha = edge * 0.92;
    return out;
}
