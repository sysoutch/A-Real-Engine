// Shade as in a printed comic: dots, lines or crossed lines that grow where it gets
// darker. It finds the light itself, so `look.color` stays black and everything is `glow`.
// For the surface Toon, which can have an outline.

value paper: color = #35b8f0;
value ink: color = #123fae;
value pattern: f32 = 0.0 in 0.0..2.0;    // 0 is dots, 1 is lines, 2 is crossed lines
value size: f32 = 13.0 in 4.0..40.0;     // How many dots or lines there are per meter
value sun: vec3 = (-0.5, 0.75, 0.55);    // Where the light comes from

// How much ink lies at a place: 1 inside of a line that is `width` of the way wide.
fn stroke(place: f32, width: f32) -> f32 {
    let soft = max(fwidth(place), 0.0001);
    let far = abs(fract(place) - 0.5) * 2.0;
    return smoothstep(width + soft, width - soft, far) * step(0.02, width);
}

fn surface(at: Place, look: Look) -> Look {
    var out = look;
    // The pattern lies on a sheet that faces the camera, and stays with the object.
    let ahead = normalize(at.world + at.view * at.distance - at.origin);
    let right = normalize(cross(vec3(0.0, 1.0, 0.0), ahead));
    let up = cross(ahead, right);
    let off = at.world - at.origin;
    let flat_place = vec2(dot(off, right), dot(off, up)) * size;
    let slanted = vec2(flat_place.x + flat_place.y, flat_place.y - flat_place.x) * 0.7071;

    let light = dot(at.normal, normalize(sun)) * 0.5 + 0.5;
    let dark = clamp((0.72 - light) / 0.5, 0.0, 1.0);

    var inked = 0.0;
    if pattern < 0.5 {
        let far = length(fract(slanted) - 0.5);
        let wide = sqrt(dark) * 0.78;
        let soft = max(fwidth(slanted.x), 0.0001);
        inked = smoothstep(wide + soft, wide - soft, far) * step(0.02, dark);
    } else {
        inked = stroke(slanted.y, dark * 0.95);
        if pattern > 1.5 {
            inked = max(inked, stroke(slanted.x, dark * 1.5 - 0.6));
        }
    }

    // One highlight with a clean edge.
    let half_way = normalize(normalize(sun) + at.view);
    let shine = smoothstep(0.975, 0.98, dot(at.normal, half_way));
    let printed = mix(paper.rgb, ink.rgb, inked);
    out.color = vec3(0.0);
    out.roughness = 1.0;
    out.glow = mix(printed, vec3(0.95), shine);
    return out;
}
