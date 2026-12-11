struct Params { vibrance: f32, shadows: f32, clarity: f32, sharpen: f32 }

// Dark areas opened up by a gamma lift weighted to the shadows, a gentle
// S-curve to keep the blacks black, midtone clarity from a wide blur,
// a small unsharp mask, and vibrance that leaves skin be.
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = sample(uv);
    let lift = params.shadows / 100.0;
    let clarity = params.clarity / 100.0;
    let sharp = params.sharpen / 100.0;
    let base = max(c.rgb, vec3<f32>(0.0));
    var out = mix(c.rgb, pow(base, vec3<f32>(0.75)), shadows(c.rgb) * lift);
    out = s_curve(out, 0.15);
    out = out + (c.rgb - soften(uv, 10.0)) * clarity * 0.6 * midtones(c.rgb);
    out = out + (c.rgb - soften(uv, 2.0)) * sharp * 1.2;
    let keep = 1.0 - skin_mask(c.rgb) * 0.6;
    out = mix(out, vibrance(out, params.vibrance / 100.0 * 1.4), keep);
    return vec4<f32>(out, c.a);
}
