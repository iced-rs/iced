/// Returns the bounds of the quad at `pos`/`scale` expanded to fully
/// contain its shadow (offset + blur).
///
/// The returned `vec4` is `[pos.x, pos.y, scale.x, scale.y]`.
fn shadow_expanded_bounds(
    pos: vec2<f32>,
    scale: vec2<f32>,
    shadow_offset: vec2<f32>,
    shadow_blur_radius: f32
) -> vec4<f32> {
    let support = shadow_blur_radius * 1.25;

    return vec4<f32>(
        pos + min(shadow_offset, vec2<f32>(0.0, 0.0)) - support,
        scale + vec2<f32>(abs(shadow_offset.x), abs(shadow_offset.y)) + support * 2.0
    );
}

fn erfc(x: f32) -> f32 {
    let ax = abs(x);
    let t = 1.0 / (1.0 + 0.3275911 * ax);
    let y = t * exp(-ax * ax)
        * (0.254829592 + t * (-0.284496736 + t * (1.421413741 + t * (-1.453152027 + t * 1.061405429))));

    return select(2.0 - y, y, x >= 0.0);
}

/// Mixes the shadow of the quad with bounds `pos`/`scale` (the quad
/// itself, not the shadow-expanded bounds) into `quad_color`.
///
/// The shadow is only blended in where the quad itself is transparent
/// (`1.0 - quad_alpha`), so it never covers the quad's own color.
fn mix_shadow(
    quad_color: vec4<f32>,
    quad_alpha: f32,
    position: vec2<f32>,
    pos: vec2<f32>,
    scale: vec2<f32>,
    border_radius: vec4<f32>,
    shadow_color: vec4<f32>,
    shadow_offset: vec2<f32>,
    shadow_blur_radius: f32
) -> vec4<f32> {
    var dist: f32 = rounded_box_sdf(
        -(position - pos - shadow_offset - scale / 2.0) * 2.0,
        scale,
        border_radius * 2.0
    ) / 2.0;

    let sigma = shadow_blur_radius * 0.5;

    var shadow_alpha: f32;
    if sigma <= 0.0 {
        shadow_alpha = select(0.0, 1.0, dist <= 0.0);
    } else if dist > 2.5 * sigma {
        shadow_alpha = 0.0;
    } else if all(border_radius == vec4(0.0)) {
        let center = pos + shadow_offset + scale * 0.5;
        let inv = 0.70710678 / sigma;
        let fx = 0.5 * erfc((center.x - scale.x * 0.5 - position.x) * inv)
            - 0.5 * erfc((center.x + scale.x * 0.5 - position.x) * inv);
        let fy = 0.5 * erfc((center.y - scale.y * 0.5 - position.y) * inv)
            - 0.5 * erfc((center.y + scale.y * 0.5 - position.y) * inv);
        shadow_alpha = fx * fy;
    } else {
        shadow_alpha = 0.5 * erfc(dist * 0.70710678 / sigma);
    }

    return mix(quad_color, shadow_color, (1.0 - quad_alpha) * shadow_alpha);
}
