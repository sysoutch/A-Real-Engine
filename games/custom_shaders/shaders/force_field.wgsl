// A shield around something, for a sphere. Rings run over it from where it was hit.
// The material needs "See-through: Glass".

value tint: color = #3f8cff;
value hot: color = #ffb52e;              // Where it was hit
value cells: f32 = 15.0 in 4.0..40.0;    // How many cells there are around it
value hit: vec3 = (0, 0, 0);             // Where, from the middle of the sphere
value age: f32 = 100.0;                  // How many seconds ago

// How far a place is from the edge of its six-sided cell: 0 at the edge, 1 in the
// middle. And a number that is different for each cell.
fn cell(place: vec2<f32>) -> vec2<f32> {
    let step_size = vec2(1.0, 1.7320508);
    let a = place - step_size * round(place / step_size);
    let shifted = place - step_size * 0.5;
    let b = shifted - step_size * round(shifted / step_size);
    let near = select(b, a, dot(a, a) < dot(b, b));
    let q = abs(near);
    return vec2(1.0 - max(q.x, dot(q, vec2(0.5, 0.8660254))) * 2.0, hash2(round((place - near) * 4.0)));
}

fn surface(at: Place, look: Look) -> Look {
    var out = look;
    let off = normalize(at.world - at.origin);
    // The cells keep their shape near the middle, and fade towards the poles.
    let around = atan2(off.x, off.z) / 6.2831853 + 0.5;
    let place = vec2(around * cells, off.y * cells * 0.36);
    let found = cell(place);
    let line = 1.0 - smoothstep(0.03, 0.15, found.x);
    let pole = 1.0 - smoothstep(0.72, 0.95, abs(off.y));

    let rim = pow(1.0 - abs(dot(at.normal, at.view)), 2.2);
    let blink = pow(0.5 + 0.5 * sin(at.time * 1.6 + found.y * 40.0), 6.0);
    var power = rim * 1.1 + (line * 0.5 + blink * 0.16) * pole;

    // A ring that runs away from the hit and gets weaker.
    let far = acos(clamp(dot(off, normalize(hit + vec3(0.0, 0.0001, 0.0))), -1.0, 1.0));
    let ring = exp(-pow((far - age * 2.6) * 6.0, 2.0)) * exp(-age * 1.5);
    let spot = exp(-far * far * 18.0) * exp(-age * 3.0);
    let struck = clamp((ring + spot * 1.5) * (0.45 + line), 0.0, 2.0);

    if !at.front {
        power *= 0.35;
    }
    out.color = vec3(0.0);
    out.roughness = 1.0;
    out.glow = tint.rgb * power * 1.7 + hot.rgb * struck * 2.6;
    out.alpha = clamp(power * 0.55 + struck * 0.6 + 0.04, 0.0, 0.92);
    return out;
}
