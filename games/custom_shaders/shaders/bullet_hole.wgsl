// A hole that a bullet leaves, on a small plane that lies on the surface. The
// material needs "See-through: Holes". Every hole looks different by its place, so
// hundreds of them are still one material, and drawn at once.

value stone: color = #d9d2c4;          // The fresh break around the hole
value soot: color = #1c1a19;           // Inside

fn surface(at: Place, look: Look) -> Look {
    var out = look;
    let off = at.uv * 2.0 - 1.0;
    let seed = hash2(at.origin.xy * 7.0 + at.origin.zz) * 40.0;
    let far = length(off);
    // Uneven in every direction.
    let uneven = noise(off / max(far, 0.01) * 2.2 + seed) * 0.6 + noise(off * 5.0 + seed) * 0.4;
    let edge = 0.5 + uneven * 0.5;
    let hole = 0.2 + uneven * 0.09;

    out.alpha = 0.5 + (edge - far) * 4.0;
    let inside = 1.0 - smoothstep(hole - 0.03, hole + 0.03, far);
    let chips = noise(off * 9.0 + seed);
    let crater = mix(stone.rgb * (0.65 + chips * 0.5), soot.rgb, inside);
    let burnt = smoothstep(hole + 0.22, hole, far);
    out.color = mix(crater, soot.rgb, burnt * 0.6);
    // The walls of the crater fall towards its middle.
    let steep = (1.0 - inside) * 1.1;
    out.normal = bumped(at, normalize(vec3(-off.x * steep, off.y * steep, 0.8) + vec3(chips - 0.5, 0.5 - chips, 0.0) * 0.5));
    out.roughness = 1.0;
    out.shade = mix(1.0, 0.1, inside);
    return out;
}

// A little above the surface, or both would be in the same place.
fn vertex(point: Point) -> Point {
    var out = point;
    out.position += point.normal * 0.004;
    return out;
}
