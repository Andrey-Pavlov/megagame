shader_type spatial;
render_mode blend_mix, cull_disabled, depth_draw_never, specular_schlick_ggx;
// Glass: nearly clear when you look straight through it, a mirror for the sky
// at a flat angle, slightly green, and white where it is broken.

uniform vec3 zenith : source_color = vec3(0.36, 0.56, 0.77);
uniform vec3 horizon : source_color = vec3(0.79, 0.85, 0.89);
uniform vec3 ground : source_color = vec3(0.30, 0.34, 0.26);

varying flat vec4 paint;

void vertex() {
	paint = COLOR;
}

void fragment() {
	vec3 n = normalize(NORMAL);
	float facing = abs(dot(n, VIEW));
	float mirror = 0.05 + 0.95 * pow(1.0 - facing, 5.0);
	vec3 away = (INV_VIEW_MATRIX * vec4(reflect(-VIEW, n), 0.0)).xyz;
	vec3 sky = mix(horizon, zenith, smoothstep(0.0, 0.7, away.y));
	// Rows of soft shapes stand for whatever the street reflects.
	sky = mix(sky, ground, smoothstep(0.05, -0.05, away.y + 0.05 * sin(atan(away.z, away.x) * 9.0)));
	vec3 tint = pow(paint.rgb, vec3(2.2));
	bool broken = paint.a > 0.8 && paint.r > 0.9;
	if (broken) {
		ALBEDO = vec3(0.80, 0.92, 0.93);
		ALPHA = 0.8;
		ROUGHNESS = 0.35;
	} else {
		// Longer way through the glass at a flat angle: more colour.
		float body = clamp(paint.a * 0.55 / max(facing, 0.35), 0.0, 0.9);
		float all = body + mirror * (1.0 - body);
		ALBEDO = tint * body / all * 0.6;
		EMISSION = sky * mirror * (1.0 - body) / all * 1.1;
		ALPHA = all;
		ROUGHNESS = 0.04;
		SPECULAR = 0.6;
	}
}
