// What lies between a place and the camera: fog, or water when the camera is below it.

// Daylight that reaches below the surface of the water.
fn water_light() -> vec3<f32> {
    return globals.sun_color.rgb * max(globals.sun_direction.y, 0.0) * 0.28
        + globals.horizon.rgb * globals.counts.y * 0.6;
}

// What one sees under water when nothing is near: brighter towards the surface.
fn water_haze(direction: vec3<f32>) -> vec3<f32> {
    let below = max(globals.water.x - globals.camera.y, 0.0);
    let up = clamp(direction.y * 0.5 + 0.5, 0.0, 1.0);
    let body = mix(globals.water_deep.rgb, globals.water_color.rgb, 0.3 + 0.7 * up * up);
    return body * water_light() * (0.35 + 0.65 * exp(-below * 0.25));
}

// Water swallows red light first, then everything fades into the haze.
fn under_water(color: vec3<f32>, offset: vec3<f32>) -> vec3<f32> {
    let distance = length(offset);
    let reach = max(globals.water.y, 0.1);
    let kept = exp(-distance / reach * vec3<f32>(1.1, 0.42, 0.34));
    let haze = 1.0 - exp(-distance / (reach * 2.2));
    return mix(color * kept, water_haze(offset / max(distance, 0.0001)), haze);
}

// How deep below the waves the glass of the camera is where it looks in this
// direction. Negative above them. Waves pass over the glass, so one picture
// can be under water in its lower part and above it in the rest.
fn lens_depth(direction: vec3<f32>) -> f32 {
    if !HAS_WATER {
        return -1.0;
    }
    if globals.counts.w < 0.5 {
        return -1.0;
    }
    // The glass is where the picture starts, which is also where it cuts off
    // the surface of the water. Any other place would give a second line next
    // to that cut.
    let ahead = globals.view_proj * vec4<f32>(globals.camera.xyz + direction, 1.0);
    let glass = globals.inv_view_proj * vec4<f32>(ahead.xy / max(ahead.w, 0.0001), 0.0, 1.0);
    let place = glass.xyz / glass.w;
    let area = globals.water_area;
    if place.x < area.x || place.z < area.y || place.x > area.z || place.z > area.w {
        return -1.0;
    }
    let size = max(globals.water_waves.z, 0.01);
    let wave = waves(place.xz / size, globals.camera.w * globals.water_waves.y, 0.0).x;
    return globals.water.x + wave * globals.water_waves.x - place.y;
}

// How much of what is seen is fog.
// How much of a place the fog hides. `offset` leads there from the camera.
fn fog_share(offset: vec3<f32>) -> f32 {
    // The kinds of fog that are not the engine's own grow with the depth.
    let m = globals.view_proj;
    let ahead = normalize(vec3<f32>(m[0].z, m[1].z, m[2].z));
    let distance = select(length(offset), max(dot(offset, ahead), 0.0), globals.fog.x > 0.5);
    if globals.fog.x > 1.5 {
        return smoothstep(globals.fog.y, globals.fog.z, distance);
    }
    let thick = distance * globals.horizon.a;
    return 1.0 - exp(-select(thick, thick * thick, globals.fog.x > 0.5));
}

// Adds what lies between the camera and a place, and makes the light ready for
// the picture.
fn finish(color: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    let offset = world - globals.camera.xyz;
    let fog = fog_share(offset);
    var fogged = mix(color, globals.horizon.rgb, fog);
    if lens_depth(offset / max(length(offset), 0.0001)) > 0.0 {
        fogged = under_water(color, offset);
    }
    return encode_target(store_light(fogged));
}
