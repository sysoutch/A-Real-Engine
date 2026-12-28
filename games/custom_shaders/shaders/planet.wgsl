// A planet: land, sea, clouds and a thin air around it, all from noise. It turns by
// itself, and where the sun does not reach, cities shine.

value sea: color = #0b3f8a;
value land: color = #3f7d34;
value desert: color = #c7a35a;
value air: color = #59a8ff;
value water: f32 = 0.52 in 0.2..0.8;     // How much of it is sea
value turning: f32 = 0.12 in 0.0..1.0;   // How fast it turns
value sun: vec3 = (-0.5, 0.75, 0.55);    // Where the light comes from
value seed: f32 = 3.0 in 0.0..50.0;      // Each number is another planet

// Noise in space, from two layers of the flat one.
fn noise3(place: vec3<f32>) -> f32 {
    let layer = floor(place.z);
    let t = place.z - layer;
    let shift = vec2(37.0, 17.0);
    return mix(noise(place.xy + layer * shift), noise(place.xy + (layer + 1.0) * shift), t * t * (3.0 - 2.0 * t));
}

fn rough3(place: vec3<f32>) -> f32 {
    return noise3(place) * 0.5 + noise3(place * 2.1 + 5.0) * 0.27 + noise3(place * 4.3 + 9.0) * 0.15
        + noise3(place * 8.7 + 2.0) * 0.08;
}

fn turned(place: vec3<f32>, angle: f32) -> vec3<f32> {
    let c = cos(angle);
    let s = sin(angle);
    return vec3(place.x * c + place.z * s, place.y, place.z * c - place.x * s);
}

fn surface(at: Place, look: Look) -> Look {
    var out = look;
    let out_of = normalize(at.local);
    let place = turned(out_of, at.time * turning) * 2.0 + seed + 20.0;
    let high = rough3(place);
    let shore = high - water;
    let on_land = smoothstep(-0.004, 0.008, shore);

    let dry = smoothstep(0.42, 0.6, noise3(place * 1.7 + 30.0));
    var ground = mix(land.rgb, desert.rgb, dry);
    ground = mix(ground, vec3(0.30, 0.25, 0.21), smoothstep(0.08, 0.17, shore));
    // Snow on mountains and at the poles.
    let cold = smoothstep(0.74, 0.86, abs(out_of.y) + (high - 0.5) * 0.5);
    ground = mix(ground, vec3(0.92), max(cold, smoothstep(0.17, 0.21, shore)));
    let shallow = smoothstep(-0.09, 0.0, shore);
    let wet = mix(sea.rgb, sea.rgb * 1.5 + vec3(0.02, 0.18, 0.16), shallow);
    out.color = mix(mix(wet, vec3(0.85), cold), ground, on_land);
    out.roughness = mix(0.28, 0.95, max(on_land, cold));

    let sky = turned(out_of, at.time * turning * 1.35) * 2.6 + seed + 60.0;
    let bent = sky + noise3(sky * 1.4) * 0.5;
    let cloud = smoothstep(0.57, 0.74, rough3(bent * vec3(1.0, 1.4, 1.0)));
    out.color = mix(out.color, vec3(0.95), cloud * 0.92);
    out.roughness = mix(out.roughness, 1.0, cloud);


    let light = dot(at.normal, normalize(sun));
    let night = smoothstep(0.1, -0.2, light);
    let lamps = smoothstep(0.66, 0.8, noise3(place * 22.0)) * smoothstep(0.45, 0.6, noise3(place * 4.0 + 8.0));
    out.glow = vec3(1.0, 0.62, 0.22) * lamps * night * on_land * (1.0 - cloud) * 2.5;
    // The air is seen along the rim, where the sun shines.
    let rim = pow(1.0 - clamp(dot(at.normal, at.view), 0.0, 1.0), 2.6);
    out.glow += air.rgb * rim * (0.25 + 1.1 * smoothstep(-0.3, 0.6, light));
    return out;
}
