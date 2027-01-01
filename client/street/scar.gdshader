shader_type spatial;
render_mode blend_mix, diffuse_lambert, depth_draw_never;
// A chipped scar in something hard: broken out in the middle, black from soot, with
// scratches and small pits around it where fragments hit at a flat angle.

uniform vec3 fresh : source_color;
varying flat float own;

float chance(vec2 p) {
	return fract(sin(dot(p, vec2(12.9898, 78.233)) + own) * 43758.5);
}

void vertex() {
	own = fract(MODEL_MATRIX[3].x * 7.13 + MODEL_MATRIX[3].z * 3.77) * 50.0;
}

void fragment() {
	vec2 p = (UV - 0.5) * 2.0;
	float far = length(p);
	float turn = atan(p.y, p.x) / TAU + 0.5;
	// The middle: an uneven edge made of flakes.
	float edge = 0.26 + 0.05 * sin(turn * TAU * 3.0 + own) + 0.035 * sin(turn * TAU * 7.0 + own * 2.0) + 0.02 * sin(turn * TAU * 13.0);
	float core = smoothstep(edge + 0.02, edge - 0.02, far);
	float flake = chance(floor(p * 14.0 + sin(p.yx * 9.0)));
	// Scratches: one in each of many narrow sectors, each with its own length.
	float n = floor(turn * 46.0);
	float across = abs(fract(turn * 46.0) - 0.5) * far * TAU / 46.0;
	float begin = 0.30 + 0.5 * chance(vec2(n, 3.0));
	float long = 0.05 + 0.16 * chance(vec2(n, 8.0));
	float thin = 0.012 * step(0.35, chance(vec2(n, 5.0)));
	float mark = smoothstep(thin, thin * 0.4, across) * smoothstep(begin, begin + 0.02, far) * smoothstep(begin + long, begin + long * 0.6, far);
	float soot = smoothstep(0.95, 0.1, far) * (0.35 + 0.25 * flake);
	float open = max(core, mark);
	ALBEDO = mix(vec3(0.05, 0.045, 0.04), fresh * (0.72 + 0.4 * flake), open * (1.0 - 0.45 * smoothstep(0.24, 0.0, far)));
	ALPHA = clamp(max(open, soot), 0.0, 1.0);
	ROUGHNESS = 1.0;
}
