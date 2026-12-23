// A liquid that fills a closed mesh up to a level, such as a cylinder in a
// glass. The material needs "See-through: Holes" and "Show both sides": where the
// front is cut away one sees the inside of the back, which is painted like the
// surface of the liquid.

value liquid: color = #c0182a;
value fill: f32 = 0.7 in 0.0..1.0;       // How full it is
value height: f32 = 1.0 in 0.1..3.0;     // How high the mesh is, in meters
value tilt: vec2 = (0, 0);               // How far the surface leans, along X and Z
value waves: f32 = 0.006 in 0.0..0.05;   // How high the waves are, in meters
value shine: f32 = 0.25 in 0.0..2.0;     // How much it glows by itself

fn surface(at: Place, look: Look) -> Look {
    var out = look;
    let off = at.world - at.origin;
    let wave = sin(off.x * 17.0 + at.time * 3.1) + sin(off.z * 13.0 - at.time * 2.3);
    // A little more than the mesh is high, so that empty is empty and full is full.
    let level = (fill * 1.02 - 0.51) * height + dot(off.xz, tilt) + wave * waves * 0.5;
    let below = level - off.y;
    // What is less than the limit of the material, 0.5, is a hole.
    out.alpha = 0.5 + below * 20.0;
    out.roughness = 0.25;
    if at.front {
        // Bubbles rise in it, and it gets darker further down.
        let bubble = noise(vec2(off.x + off.z, off.y - at.time * 0.12) * vec2(26.0, 18.0));
        let foam = 1.0 - smoothstep(0.0, 0.035, below);
        out.color = liquid.rgb * mix(1.0, 0.35, clamp(below / height, 0.0, 1.0));
        out.color += (smoothstep(0.86, 0.95, bubble) * 0.25 + foam * 0.35) * (liquid.rgb + 0.1);
    } else {
        out.color = liquid.rgb * 1.3 + 0.03;
        out.normal = normalize(vec3(-tilt.x, 1.0, -tilt.y));
    }
    out.glow = out.color * shine;
    return out;
}
