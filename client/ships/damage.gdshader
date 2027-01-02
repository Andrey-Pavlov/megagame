shader_type spatial;
render_mode unshaded, blend_mix, depth_draw_never, depth_test_disabled, cull_disabled, shadows_disabled;
// Damage on the plan: a wall that is gone, a shot hole, a closed hole, a dent.

varying flat vec4 what;    // kind, sides that border on more damage, number, leads to space
varying flat vec2 size;

void vertex() {
	what = INSTANCE_CUSTOM;
	size = vec2(length(MODEL_MATRIX[0].xyz), length(MODEL_MATRIX[1].xyz));
}

float rough(float along) {
	return 0.5 + 0.25 * sin(along * 5.3 + what.z * 2.1) + 0.25 * sin(along * 11.7 + what.z * 4.7);
}

void fragment() {
	int kind = int(what.x + 0.5);
	int open = int(what.y + 0.5);
	bool space = what.w > 0.5;
	vec3 hot = space ? vec3(1.0, 0.16, 0.12) : vec3(1.0, 0.55, 0.15);
	if (kind == 0) {
		// Ragged edges, but only where whole metal begins.
		vec2 left = UV * size;
		vec2 right = (1.0 - UV) * size;
		float rim = 100.0;
		if ((open & 1) == 0) { rim = min(rim, left.x - 0.25 * rough(left.y)); }
		if ((open & 2) == 0) { rim = min(rim, right.x - 0.25 * rough(left.y + 3.0)); }
		if ((open & 4) == 0) { rim = min(rim, left.y - 0.2 * rough(left.x + 7.0)); }
		if ((open & 8) == 0) { rim = min(rim, right.y - 0.2 * rough(left.x + 11.0)); }
		if (rim < 0.0) { discard; }
		float line = 1.0 - smoothstep(0.1, 0.32, rim);
		ALBEDO = mix(vec3(0.10, 0.0, 0.01), hot, line);
		ALPHA = mix(space ? 0.8 : 0.45, 1.0, line);
	} else if (kind == 3) {
		float fold = abs(fract((UV.x * size.x + UV.y * size.y) * 0.9) - 0.5);
		ALBEDO = vec3(0.80, 0.72, 1.0);
		ALPHA = 0.10 + 0.35 * smoothstep(0.36, 0.44, fold);
	} else {
		float far = length(UV - 0.5) * 2.0;
		if (far > 1.0) { discard; }
		float line = smoothstep(0.5, 0.62, far);
		ALBEDO = kind == 2 ? vec3(0.35, 1.0, 0.6) * mix(0.7, 1.0, line) : mix(vec3(0.02, 0.0, 0.0), hot, line);
		ALPHA = 1.0;
	}
}
