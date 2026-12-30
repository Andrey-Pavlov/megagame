shader_type spatial;
render_mode cull_disabled, world_vertex_coords, depth_draw_never;
#include "bend.gdshaderinc"

varying flat vec4 look;
varying flat float broken;
varying vec3 home;

// Cracks: the borders between cells around points that are spread at random.
// The pattern repeats after one box, so that it runs on from box to box.
vec3 spot(vec3 cell) {
	cell = mod(cell, 4.0);
	vec3 p = vec3(dot(cell, vec3(127.1, 311.7, 74.7)), dot(cell, vec3(269.5, 183.3, 246.1)), dot(cell, vec3(113.5, 271.9, 124.6)));
	return fract(sin(p) * 437.585);
}

float cracks(vec3 p) {
	p *= 4.0;
	vec3 base = floor(p);
	float first = 9.0;
	float second = 9.0;
	for (int i = 0; i < 27; i++) {
		vec3 cell = base + vec3(float(i % 3), float(i / 3 % 3), float(i / 9)) - 1.0;
		vec3 d = cell + spot(cell) - p;
		float far = dot(d, d);
		if (far < first) {
			second = first;
			first = far;
		} else {
			second = min(second, far);
		}
	}
	float gap = sqrt(second) - sqrt(first);
	return 1.0 - smoothstep(0.0, 0.012 + 1.2 * fwidth(gap), gap);
}

void vertex() {
	home = VERTEX;
	broken = mod(UV.y + 0.5, 2.0) - 0.5;
	look = bend(VERTEX, UV);
}

void fragment() {
	vec3 n = facing(VERTEX, VIEW);
	// Glass reflects about 4% head on and almost everything at a flat angle.
	float mirror = 0.04 + 0.96 * pow(1.0 - clamp(dot(n, VIEW), 0.0, 1.0), 5.0);
	ALBEDO = look.rgb;
	ROUGHNESS = 0.03;
	SPECULAR = 0.5;
	ALPHA = clamp(look.a + mirror * 0.8, 0.0, 0.95);
	if (broken > 0.5) {
		float line = cracks(home);
		ALBEDO = mix(ALBEDO, vec3(0.85, 0.93, 0.92), line * 0.8);
		ROUGHNESS = mix(0.15, 0.7, line);
		ALPHA = max(ALPHA + 0.08, line * 0.6);
	}
	NORMAL = n;
}
