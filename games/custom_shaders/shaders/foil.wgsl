// Foil or oil on water: the color depends on where one looks from.

value strength: f32 = 1.0 in 0.0..1.0;   // How colorful it is
value bands: f32 = 1.6 in 0.2..6.0;      // How often the colors repeat
value flow: f32 = 0.25 in 0.0..2.0;      // How much they move by themselves
value glitter: f32 = 0.6 in 0.0..2.0;

fn rainbow(place: f32) -> vec3<f32> {
    return 0.5 + 0.5 * cos(6.2831853 * (place + vec3(0.0, 0.33, 0.67)));
}

fn surface(at: Place, look: Look) -> Look {
    var out = look;
    let off = at.local * 3.0;
    let uneven = noise(off.xy * 1.7 + 30.0) + noise(off.yz * 1.9 + 50.0);
    let facing = clamp(dot(at.normal, at.view), 0.0, 1.0);
    let color = rainbow((1.0 - facing) * bands + uneven * 0.45 + at.time * flow * 0.3);
    out.color = mix(look.color, color * color * 0.9 + 0.04, strength);
    out.metal = 0.7;
    out.roughness = 0.22;
    // Small flakes that light up one after the other.
    let flake = hash2(floor(at.uv * vec2(300.0, 150.0)));
    let turn = fract(flake * 7.0 + facing * 3.0 + at.time * 0.15);
    out.glow = color * (0.26 + pow(1.0 - facing, 3.0) * 0.5);
    out.glow += (color + 0.4) * smoothstep(0.975, 1.0, turn) * glitter * 1.4;
    return out;
}
