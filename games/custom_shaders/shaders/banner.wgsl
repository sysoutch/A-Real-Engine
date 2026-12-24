// Cloth that hangs from its upper edge and moves in the wind. For a plane with
// many corners. Its shadow moves too.

value first: color = #b5352b;
value second: color = #e9dcc0;
value stripes: f32 = 5.0 in 1.0..20.0;
value wind: f32 = 0.14 in 0.0..0.6;      // How far it moves, in meters

fn surface(at: Place, look: Look) -> Look {
    var out = look;
    let across = at.uv.x * stripes;
    // As soft as a pixel is large, so that the stripes have smooth edges.
    let soft = max(fwidth(across), 0.0001);
    let line = abs(fract(across * 0.5) - 0.5) * 2.0;
    out.color = mix(first.rgb, second.rgb, smoothstep(0.5 - soft, 0.5 + soft, line));
    // Threads.
    out.color *= 0.92 + 0.08 * noise(at.uv * vec2(160.0, 220.0));
    // The mesh does not know its new slope, so the bumps are found from how the
    // place changes from pixel to pixel.
    let facing = cross(dpdx(at.world), dpdy(at.world));
    if dot(facing, facing) > 0.0 {
        let n = normalize(facing);
        out.normal = n * sign(dot(n, at.view));
    }
    out.roughness = 0.9;
    return out;
}

fn vertex(point: Point) -> Point {
    var out = point;
    // Held at the top, free at the bottom.
    let free = point.uv.y * point.uv.y;
    let wave = sin(point.uv.x * 5.0 + point.uv.y * 4.0 - point.time * 2.6)
        + 0.5 * sin(point.uv.x * 11.0 - point.time * 3.9);
    out.position += point.normal * (wave * 0.6 + 0.5) * wind * free;
    return out;
}
