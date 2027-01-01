shader_type spatial;
render_mode blend_mix, depth_draw_never, cull_back;
// Thin liquid on the ground: red petrol, green coolant, blue oil, alpha blood. Smooth edges
// come from the picture's filter, the shine from how the depth changes.

uniform sampler2D wet : filter_linear, repeat_disable;
uniform vec2 count;

void vertex() {
	// Drawn a hair closer, so that far away it never flickers with the road.
	POSITION = PROJECTION_MATRIX * vec4((MODELVIEW_MATRIX * vec4(VERTEX, 1.0)).xyz * 0.998, 1.0);
}

float deep(vec2 uv) {
	vec4 v = texture(wet, uv);
	return dot(v * v, vec4(1.0));
}

void fragment() {
	vec4 v = texture(wet, UV);
	v *= v;
	float all = v.r + v.g + v.b + v.a;
	float cover = smoothstep(0.02, 0.09, all);
	if (cover < 0.01) {
		discard;
	}
	vec2 e = 1.0 / count;
	vec2 slope = vec2(deep(UV + vec2(e.x, 0.0)) - deep(UV - vec2(e.x, 0.0)), deep(UV + vec2(0.0, e.y)) - deep(UV - vec2(0.0, e.y)));
	vec3 n = normalize(vec3(-slope.x * 0.35, 1.0, -slope.y * 0.35));
	NORMAL = normalize((VIEW_MATRIX * vec4(n, 0.0)).xyz);
	vec4 share = v / all;
	// Petrol is clear and only darkens the ground, with a hint of a rainbow.
	float thin = all * 40.0 + dot(slope, vec2(9.0, 7.0));
	vec3 rainbow = 0.5 + 0.5 * cos(vec3(0.0, 2.1, 4.2) + thin);
	vec3 petrol = mix(vec3(0.07, 0.065, 0.05), rainbow * 0.22, 0.35);
	ALBEDO = share.r * petrol + share.g * vec3(0.10, 0.42, 0.20) + share.b * vec3(0.045, 0.028, 0.012) + share.a * vec3(0.13, 0.004, 0.004);
	ALPHA = cover * (share.r * 0.55 + share.g * (0.45 + 0.4 * min(all * 2.0, 1.0)) + share.b * 0.93 + share.a * 0.94);
	ROUGHNESS = mix(0.35, 0.04, smoothstep(0.05, 0.25, all));
	SPECULAR = 0.7;
}
