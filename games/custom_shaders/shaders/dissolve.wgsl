// Burns away, or comes back. The material needs "See-through: Holes" and "Show both
// sides". Scripts change `gone`.

value gone: f32 = 0.4 in 0.0..1.0;       // How much of it is gone
value stone: color = #cfc8ba;
value paint: f32 = 1.0 in 0.0..1.0;      // How much of its own color it keeps, instead of the stone
value ember: color = #ff6a10;
value size: f32 = 5.0 in 1.0..20.0;      // How fine the holes are
value edge: f32 = 0.07 in 0.01..0.3;     // How wide the glowing edge is

fn noise3(place: vec3<f32>) -> f32 {
    let layer = floor(place.z);
    let t = place.z - layer;
    let shift = vec2(37.0, 17.0);
    return mix(noise(place.xy + layer * shift), noise(place.xy + (layer + 1.0) * shift), t * t * (3.0 - 2.0 * t));
}

fn surface(at: Place, look: Look) -> Look {
    var out = look;
    let place = (at.world - at.origin) * size + 40.0;
    let pattern = noise3(place) * 0.65 + noise3(place * 2.7) * 0.35;
    // From a little below to a little above what the noise reaches.
    let left = pattern - (gone * 0.9 + 0.03);
    out.alpha = 0.5 + left * 12.0;
    let heat = 1.0 - smoothstep(0.0, edge, left);
    let burnt = 1.0 - smoothstep(edge * 0.8, edge * 2.4, left);
    out.color = mix(stone.rgb, look.color, paint) * (1.0 - burnt * 0.9);
    let is_there = step(0.001, gone);
    out.glow = ember.rgb * (heat * heat * 5.0 + burnt * 0.12) * is_there;
    out.glow += vec3(1.0, 0.8, 0.4) * pow(heat, 6.0) * 4.0 * is_there;
    if !at.front {
        out.color = vec3(0.01);
        out.glow += ember.rgb * 0.22;
    }
    return out;
}
