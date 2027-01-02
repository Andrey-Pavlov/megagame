shader_type canvas_item;
// What the eye sees through a telescopic sight: a bright round picture, black around it, and a
// dark edge that comes in from one side when the eye is not right behind it.

uniform vec2 centre = vec2(0.5);    // share of the picture
uniform vec2 eye = vec2(0.0);       // how far the eye is beside the tube, in tube radii
uniform float radius = 0.44;        // share of the picture's height
uniform float there = 0.0;          // 0 eye far away, 1 behind the scope
uniform float wide = 1.78;

float line(float d, float half_width, float pixel) {
	return 1.0 - smoothstep(half_width, half_width + pixel, abs(d));
}

void fragment() {
	vec2 p = (UV - centre) * vec2(wide, 1.0) / radius;
	float pixel = fwidth(p.y) * 1.2;
	float r = length(p);
	float tube = smoothstep(0.985, 1.0, r);
	float shadow = smoothstep(0.80, 1.02, length(p + eye));
	float rim = smoothstep(0.90, 1.0, r) * 0.55;
	float dark = max(max(tube, shadow), rim);
	// Cross: thick posts outside, thin lines and dots inside.
	float thin = max(line(p.x, 0.0015, pixel), line(p.y, 0.0015, pixel));
	float posts = max(line(p.x, 0.012, pixel) * step(0.45, p.y), line(p.y, 0.012, pixel) * step(0.45, abs(p.x)));
	float dots = 0.0;
	for (float i = 1.0; i < 5.0; i++) {
		dots = max(dots, max(1.0 - smoothstep(0.007, 0.007 + pixel, length(vec2(abs(p.x) - 0.1 * i, p.y))), 1.0 - smoothstep(0.007, 0.007 + pixel, length(vec2(p.x, abs(p.y) - 0.1 * i)))));
	}
	float mark = max(max(thin, posts), dots) * (1.0 - tube);
	// The ring of the tube catches a little light.
	float ring = smoothstep(0.985, 1.0, r) * (1.0 - smoothstep(1.02, 1.06, r)) * 0.10 * (0.6 - 0.4 * p.y);
	float a = max(dark, mark);
	COLOR = vec4(vec3(ring), a * smoothstep(0.35, 0.8, there));
}
