// Polished marble with veins.

value stone: color = #ece8e1;
value vein: color = #54586a;
value size: f32 = 1.1 in 0.2..6.0;       // Veins per meter
value polish: f32 = 0.85 in 0.0..1.0;

fn surface(at: Place, look: Look) -> Look {
    var out = look;
    let place = vec2(at.world.x + at.world.y * 0.7, at.world.z - at.world.y * 0.9) * size;
    let bend = fbm(place * 1.7) * 2.4;
    let thick = 1.0 - abs(noise(place * 1.4 + bend) * 2.0 - 1.0);
    let thin = 1.0 - abs(noise(place * 3.7 - bend * 1.3) * 2.0 - 1.0);
    let veins = pow(thick, 9.0) * 0.8 + pow(thin, 16.0) * 0.45;
    let cloud = fbm(place * 0.8 + 4.0);
    out.color = mix(stone.rgb * (0.82 + 0.22 * cloud), vein.rgb, clamp(veins, 0.0, 0.9));
    out.roughness = mix(0.8, 0.08, polish);
    return out;
}
