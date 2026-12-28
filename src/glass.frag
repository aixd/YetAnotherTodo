#version 150
uniform vec2 size;
uniform float scale;
uniform float opacity;
uniform float rounding;
uniform bool quick;
uniform bool nativeClip;
out vec4 color;

void main() {
    vec2 uv = gl_FragCoord.xy / size;
    vec2 extent = size / (2.0 * scale);
    vec2 p = (uv * 2.0 - 1.0) * extent;
    float radius = min(rounding, min(extent.x, extent.y));
    vec2 q = abs(p) - extent + radius;
    float d = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - radius;

    // Keep the list gradient uniform all the way to the rounded edge.
    vec3 tint = mix(vec3(0.82, 0.91, 1.0), vec3(0.96, 0.91, 1.0), uv.x);
    tint = mix(tint, vec3(0.79, 0.98, 0.96), 0.60 * uv.x * uv.y);
    tint = mix(tint, vec3(1.0), 0.28 * uv.y + (quick ? 0.04 : 0.14));
    float alpha = opacity;
    if (quick) {
        float glint = 0.45 + 0.55 * abs(uv.y - uv.x);
        float lip = exp(-abs(d + 1.1) * 1.7);
        tint = mix(tint, vec3(1.0), glint * (lip + 0.24 * exp(-abs(d) * 0.15)));
        alpha = mix(opacity, 1.0, glint * lip);
    }
    // Fill every pixel inside the Win32 region. Fading the same edge twice
    // leaves a dark hairline on Windows surfaces that ignore framebuffer alpha.
    float coverage = nativeClip ? 1.0 : 1.0 - smoothstep(-0.5, 0.5, d * scale);
    alpha *= coverage;
    color = vec4(tint * alpha, alpha);
}
