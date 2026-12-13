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

/// Distance-field approximation of a Gaussian-blurred rounded rectangle.
/// Ported from Raph Levien's blurrr; `vello_cpu` uses the same construction
/// (<https://docs.rs/vello_cpu/0.5.0/src/vello_cpu/fine/common/rounded_blurred_rect.rs.html>).
fn blurrr(
    position: vec2<f32>,
    center: vec2<f32>,
    scale: vec2<f32>,
    border_radius: vec4<f32>,
    shadow_blur_radius: f32
) -> f32 {
    let min_edge = min(scale.x, scale.y);
    let rmax = min_edge * 0.5;
    let radius = min(
        max(max(border_radius.x, border_radius.y), max(border_radius.z, border_radius.w)),
        rmax
    );
    let s = shadow_blur_radius * 0.70710678;
    let k = 1.0 / s;
    let r0 = min(sqrt(radius * radius + s * s * 1.3225), rmax);
    let r1 = min(sqrt(radius * radius + s * s * 4.0), rmax);
    let exponent = 2.0 * r1 / r0;
    let delta = 1.25 * s
        * (exp(-0.25 * k * k * scale.x * scale.x)
            - exp(-0.25 * k * k * scale.y * scale.y));
    let w = scale.x + min(delta, 0.0);
    let h = scale.y - max(delta, 0.0);
    let norm = 0.5 * (1.0 - erfc(k * 0.5 * (max(w, h) - 0.5 * radius)));

    let x = position.x - center.x;
    let y = position.y - center.y;
    let x0 = r1 - (w * 0.5 - abs(x));
    let y0 = r1 - (h * 0.5 - abs(y));
    let x1 = max(x0, 0.0);
    let y1 = max(y0, 0.0);
    let max_fact = max(x1, y1);
    let t = select(0.0, min(x1, y1) / max_fact, max_fact > 0.0);
    let d = max_fact * pow(1.0 + pow(t, exponent), 1.0 / exponent)
        + min(max(x0, y0), 0.0)
        - r1;

    return norm * (erfc(k * d) - erfc(k * (min_edge + d)));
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
    let center = pos + shadow_offset + scale * 0.5;

    var shadow_alpha: f32;
    if sigma <= 0.0 {
        shadow_alpha = select(0.0, 1.0, dist <= 0.0);
    } else if dist > 2.5 * sigma {
        shadow_alpha = 0.0;
    } else if all(border_radius == vec4(0.0)) {
        let inv = 0.70710678 / sigma;
        let fx = 0.5 * erfc((center.x - scale.x * 0.5 - position.x) * inv)
            - 0.5 * erfc((center.x + scale.x * 0.5 - position.x) * inv);
        let fy = 0.5 * erfc((center.y - scale.y * 0.5 - position.y) * inv)
            - 0.5 * erfc((center.y + scale.y * 0.5 - position.y) * inv);
        shadow_alpha = fx * fy;
    } else {
        shadow_alpha = blurrr(position, center, scale, border_radius, shadow_blur_radius);
    }

    return mix(quad_color, shadow_color, (1.0 - quad_alpha) * shadow_alpha);
}
