// A way to somewhere else, on a plane inside of a ring. The material needs
// "See-through: Holes": what is outside of the circle is cut away.

value deep: color = #1b0638;
value bright: color = #b04dff;
value rim: color = #ffb35c;
value arms: f32 = 3.0 in 1.0..8.0;       // How many arms the swirl has
value speed: f32 = 0.5 in 0.0..3.0;

fn swirl(place: vec2<f32>, time: f32, twist: f32) -> f32 {
    let far = length(place);
    let angle = atan2(place.y, place.x) + twist / (far + 0.25) + time;
    // Around a circle the noise ends where it begins.
    let around = vec2(cos(angle), sin(angle)) * (1.2 + far * 2.2);
    let arm = 0.5 + 0.5 * sin(angle * floor(arms + 0.5) + far * 5.0);
    return fbm(around * 1.6 + vec2(far * 3.0 - time * 0.7, 11.0)) * 0.65 + arm * 0.35;
}

fn surface(at: Place, look: Look) -> Look {
    var out = look;
    let place = at.uv * 2.0 - 1.0;
    let far = length(place);
    out.alpha = 0.5 + (1.0 - far) * 30.0;

    // Three layers behind each other: further ones move less when one looks from the side.
    let side = on_screen(at.normal) * -1.0;
    var light = vec3(0.0);
    for (var layer = 0; layer < 3; layer += 1) {
        let depth = f32(layer) * 0.22;
        let here = place * (1.0 + depth) + side * depth;
        let found = swirl(here, at.time * speed * (1.0 - depth), 1.5 + depth);
        light += mix(deep.rgb, bright.rgb, smoothstep(0.42, 0.78, found)) * (1.0 - depth * 1.3);
    }
    let middle = exp(-far * far * 14.0);
    let stars = smoothstep(0.93, 0.99, hash2(floor((place * (1.4 + middle)) * 38.0))) * (1.0 - far);
    let flame = smoothstep(0.62, 1.0, far + (noise(vec2(atan2(place.y, place.x) * 4.0, at.time * 1.6)) - 0.5) * 0.22);
    out.color = vec3(0.0);
    out.roughness = 1.0;
    out.glow = light * 0.75 + vec3(1.0, 0.85, 1.0) * (middle * 1.6 + stars) + rim.rgb * flame * flame * 2.2;
    return out;
}
