shader_type spatial;
render_mode blend_mix, depth_draw_never, cull_disabled, shadows_disabled;
// A stain of blood: a blot with a ragged edge and some drops around it.

varying flat vec2 luck;
// 0 a blot, a half a smear along x, 1 a footprint along x; and how much blood.
varying flat vec2 shape;

void vertex() {
	luck = COLOR.rg;
	shape = COLOR.ba;
	POSITION = PROJECTION_MATRIX * vec4((MODELVIEW_MATRIX * vec4(VERTEX, 1.0)).xyz * 0.998, 1.0);
}

void fragment() {
	vec2 p = UV * 2.0 - 1.0;
	float a = atan(p.y, p.x);
	float r = length(p);
	float edge = 0.52 + 0.13 * sin(a * 2.0 + luck.x * 6.3) + 0.09 * sin(a * 3.0 + luck.y * 6.3) + 0.05 * sin(a * 7.0 + luck.x * 20.0);
	float cover = smoothstep(edge + 0.05, edge - 0.03, r);
	vec2 cell = floor(p * 5.0 + luck * 7.0);
	vec2 h = fract(sin(vec2(dot(cell, vec2(12.9, 78.2)), dot(cell, vec2(39.3, 11.1)))) * 43758.5);
	float drop = length(fract(p * 5.0 + luck * 7.0) - 0.3 - 0.4 * h);
	cover = max(cover, step(drop, 0.17 * h.x) * step(r, 0.95));
	if (shape.x > 0.75) {
		// Sole and heel, with the gaps of a tread.
		vec2 sole = (p - vec2(0.32, 0.0)) / vec2(0.60, 0.92);
		vec2 heel = (p + vec2(0.66, 0.0)) / vec2(0.30, 0.72);
		cover = max(step(dot(sole, sole), 1.0), step(dot(heel, heel), 1.0));
		cover *= 0.45 + 0.55 * step(0.32, fract(p.x * 5.0 + 0.3 * abs(p.y)));
		cover *= shape.y;
	} else if (shape.x > 0.25) {
		// Streaks along the way, thin at the sides and at both ends.
		float lane = p.y * 7.0 + luck.x * 9.0;
		float k = floor(lane);
		float streak = mix(fract(sin(k * 91.7 + luck.y) * 437.5), fract(sin((k + 1.0) * 91.7 + luck.y) * 437.5), smoothstep(0.0, 1.0, fract(lane)));
		cover = smoothstep(1.0, 0.45, abs(p.y)) * smoothstep(1.0, 0.72, abs(p.x)) * (0.35 + 0.75 * streak) * shape.y;
	}
	if (cover < 0.05) {
		discard;
	}
	ALBEDO = mix(vec3(0.32, 0.010, 0.008), vec3(0.18, 0.005, 0.005), smoothstep(edge, 0.0, r));
	ALPHA = cover * 0.9;
	ROUGHNESS = 0.16;
	SPECULAR = 0.6;
}
