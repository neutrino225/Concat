struct Params { amount: f32 }

// Teal into the shadows and warmth into the highlights, held back on skin;
// saturation eased, a film curve, the blacks lifted a hair and the corners
// shaded.
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = sample(uv);
    let a = params.amount / 100.0;
    let keep = 1.0 - skin_mask(c.rgb) * 0.5;
    var out = split_tone(c.rgb, vec3<f32>(-0.08, 0.02, 0.10), vec3<f32>(0.10, 0.03, -0.08), a * keep);
    out = saturation(out, 1.0 - 0.12 * a);
    out = film_curve(out, 0.35 * a, 0.3 * a);
    out = fade(out, 0.025 * a);
    out = vignette(out, uv, 0.25 * a);
    return vec4<f32>(out, c.a);
}
