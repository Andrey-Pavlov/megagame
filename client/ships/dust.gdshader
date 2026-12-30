shader_type spatial;
render_mode unshaded, blend_add, depth_draw_never, cull_disabled, shadows_disabled;
// Specks that fly in straight lines, as things do in a vacuum. The graphics card
// works out where each one is now.

uniform sampler2D specks : filter_nearest, repeat_disable;
uniform float now = 0.0;
uniform float scale = 1.0;
varying flat vec4 tint;
varying vec2 spot;

void vertex() {
	int id = int(UV.x + 0.5);
	vec4 a = texelFetch(specks, ivec2(0, id), 0);
	vec4 b = texelFetch(specks, ivec2(1, id), 0);
	vec4 c = texelFetch(specks, ivec2(2, id), 0);
	float age = now - a.w;
	float life = b.w;
	spot = VERTEX.xy;
	if (age < 0.0 || age > life || life <= 0.0) {
		VERTEX = vec3(0.0);
		tint = vec4(0.0);
	} else {
		float part = age / life;
		vec3 at = a.xyz + b.xyz * age;
		int what = int(c.x + 0.5);
		float size = c.y * (what == 4 ? 1.0 : 1.0 + part * 7.0) * scale;
		vec3 right = INV_VIEW_MATRIX[0].xyz;
		vec3 up = INV_VIEW_MATRIX[1].xyz;
		if (what == 4 || what == 1 || what == 2) {
			// Drops and sparks are drawn out along their path.
			vec3 way = b.xyz - dot(b.xyz, INV_VIEW_MATRIX[2].xyz) * INV_VIEW_MATRIX[2].xyz;
			if (length(way) > 1e-6) {
				up = normalize(way) * (what == 4 ? 7.0 : 2.5);
				right = normalize(cross(up, INV_VIEW_MATRIX[2].xyz));
			}
		}
		VERTEX = at + (right * VERTEX.x + up * VERTEX.y) * size;
		vec3 colours[5] = { vec3(0.62, 0.75, 0.9), vec3(0.95, 0.6, 0.12), vec3(0.4, 0.75, 1.0), vec3(1.0, 0.42, 0.1), vec3(1.0, 0.75, 0.4) };
		float strong[5] = { 0.10, 0.30, 0.26, 0.42, 1.6 };
		vec3 colour = colours[what];
		if (what == 3) {
			colour = mix(vec3(1.0, 0.8, 0.45), vec3(0.8, 0.12, 0.02), part);
		}
		tint = vec4(colour, strong[what] * c.z * (1.0 - part) * (1.0 - part));
	}
}

void fragment() {
	float far = length(spot) * 2.0;
	ALBEDO = tint.rgb;
	ALPHA = tint.a * clamp(1.0 - far, 0.0, 1.0);
}
