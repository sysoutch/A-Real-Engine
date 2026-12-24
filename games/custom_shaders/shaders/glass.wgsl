// Glass that bends what is behind it. The material needs "See-through: Glass".

value tint: color = #e6f5f2;            // What white looks like through it
value bend: f32 = 0.05 in 0.0..0.3;     // How far it moves what is behind it
value ripples: f32 = 0.0 in 0.0..1.0;   // How uneven it is
value size: f32 = 5.0 in 1.0..30.0;     // How many ripples there are per meter

fn surface(at: Place, look: Look) -> Look {
    var out = look;
    let place = (at.world.xy + at.world.zz * 0.7) * size;
    let step = 0.1;
    let here = noise(place);
    let slope = vec2(noise(place + vec2(step, 0.0)) - here, noise(place + vec2(0.0, step)) - here);
    out.normal = normalize(at.normal + vec3(slope / step, 0.0) * ripples);

    // At its rim one looks along the glass, where it mirrors most.
    let rim = pow(1.0 - clamp(dot(out.normal, at.view), 0.0, 1.0), 3.0);
    let seen = behind(at, on_screen(out.normal) * -bend);
    out.behind = vec4(seen.rgb * mix(tint.rgb, tint.rgb * 0.55, rim), seen.a);

    // The glass itself, over that.
    out.color = tint.rgb * 0.5;
    out.alpha = mix(0.05, 0.55, rim);
    if seen.a <= 0.0 {
        // With low quality this is all there is, so it has to show the tint.
        out.color = tint.rgb * tint.rgb * tint.rgb * 0.6;
        out.alpha = mix(0.45, 0.75, rim);
    }
    out.roughness = 0.04;
    return out;
}
