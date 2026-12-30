shader_type spatial;
render_mode unshaded, cull_disabled, depth_draw_never, shadows_disabled, fog_disabled, blend_premul_alpha;
// A flame that always faces the eye but stays upright.

uniform sampler2D noise : filter_linear, repeat_enable;
uniform sampler3D air : filter_linear, repeat_disable;
uniform vec3 low;
uniform vec3 size;
uniform float time;

varying flat vec3 own;
varying flat float clear;

void vertex() {
	own = INSTANCE_CUSTOM.rgb;
	// One number carries both the phase and how far it leans along x.
	float packed = floor(own.x * 0.5);
	own.x -= packed * 2.0;
	vec3 lean = vec3(packed / 20.0 - 2.0, 0.0, INSTANCE_CUSTOM.a);
	vec3 at = MODEL_MATRIX[3].xyz;
	vec3 to = CAMERA_POSITION_WORLD - at;
	vec3 side = normalize(vec3(to.z, 0.0, -to.x) + vec3(1e-4, 0.0, 0.0));
	vec3 spot = at + side * VERTEX.x * own.y * 1.5 + vec3(0.0, VERTEX.y * own.z * 1.25, 0.0);
	spot += lean * own.z * VERTEX.y * VERTEX.y * 0.8;
	// A little towards the eye, out of whatever burns.
	spot += normalize(to) * min(0.12, own.y * 0.3);
	VERTEX = (inverse(MODEL_MATRIX) * vec4(spot, 1.0)).xyz;
	// How much smoke is in between?
	float thick = 0.0;
	vec3 middle = at + vec3(0.0, own.z * 0.4, 0.0);
	for (int i = 0; i < 6; i++) {
		vec3 p = mix(middle, CAMERA_POSITION_WORLD, (float(i) + 0.5) / 6.0);
		vec3 q = (p - low) / size;
		if (all(greaterThan(q, vec3(0.0))) && all(lessThan(q, vec3(1.0)))) {
			vec3 c = textureLod(air, q.xzy, 0.0).rgb;
			thick += dot(c * c, vec3(8.0));
		}
	}
	// Bright flames are still seen where other things are not.
	clear = exp(-0.45 * thick * length(to) / 6.0);
}

void fragment() {
	vec2 p = vec2((UV.x - 0.5) * 2.0, 1.0 - UV.y);
	float t = time * (1.5 / sqrt(max(own.z, 0.15)));
	float k = own.x * 17.0;
	float a = texture(noise, vec2(p.x * 0.06 * own.y / 0.4 + k, p.y * 0.07 * own.z - t * 0.075)).r;
	float b = texture(noise, vec2(p.x * 0.14 * own.y / 0.4 - k, p.y * 0.15 * own.z - t * 0.16)).g;
	float swirl = a * 0.65 + b * 0.35;
	// It sways more the higher it gets, and narrows to a tip.
	float x = p.x + (a - 0.5) * 1.3 * p.y;
	float wide = 0.72 * pow(max(1.0 - p.y, 0.0), 0.65) * smoothstep(-0.06, 0.16, p.y);
	float body = 1.0 - abs(x) / max(wide, 0.001);
	float heat = body * 1.15 + (swirl - 0.5) * 2.1 - p.y * 0.55;
	float there = smoothstep(0.0, 0.42, heat) * smoothstep(0.0, 0.10, body);
	vec3 colour = mix(vec3(0.50, 0.075, 0.006), vec3(0.95, 0.33, 0.035), smoothstep(0.03, 0.42, heat));
	colour = mix(colour, vec3(1.0, 0.68, 0.24), smoothstep(0.42, 1.05, heat));
	// The tip lets the background through, the heart does not.
	there *= clear * (0.92 - 0.45 * p.y);
	ALBEDO = colour * there;
	ALPHA = there * 0.75;
}
