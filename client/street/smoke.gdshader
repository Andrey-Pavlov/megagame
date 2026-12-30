shader_type spatial;
render_mode unshaded, cull_front, depth_draw_never, depth_test_disabled, shadows_disabled, fog_disabled;
// Looks along the line of sight through the block of air and adds up what hangs
// there: red is soot, green is dust, blue is steam.

uniform sampler3D air : filter_linear, repeat_disable;
uniform sampler3D whirls : filter_linear, repeat_enable;
uniform sampler2D depth : hint_depth_texture, filter_nearest;
uniform vec3 low;          // of the whole texture, in metres
uniform vec3 size;
uniform vec3 from;         // the part where something is
uniform vec3 to;
uniform float drift;
uniform int steps = 20;

varying vec3 spot;

void vertex() {
	spot = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
	vec3 eye = CAMERA_POSITION_WORLD;
	vec3 way = spot - eye;
	float far = length(way);
	way /= far;
	vec3 a = (from - eye) / way;
	vec3 b = (to - eye) / way;
	vec3 n = min(a, b);
	float begin = max(max(n.x, n.y), max(n.z, 0.0));
	// Up to whatever stands behind it.
	float d = textureLod(depth, SCREEN_UV, 0.0).r;
	// The Compatibility renderer keeps depth from -1 to 1.
	vec4 v = INV_PROJECTION_MATRIX * vec4(SCREEN_UV * 2.0 - 1.0, d * 2.0 - 1.0, 1.0);
	float end = min(far, length(v.xyz / v.w));
	if (end <= begin) {
		discard;
	}
	float part = (end - begin) / float(steps);
	float t = begin + part * fract(52.9829189 * fract(dot(FRAGCOORD.xy, vec2(0.06711056, 0.00583715))));
	float left = 1.0;
	vec3 seen = vec3(0.0);
	for (int i = 0; i < steps; i++) {
		vec3 p = eye + way * t;
		t += part;
		// Empty air is most of it, and costs only this one look.
		if (dot(textureLod(air, ((p - low) / size).xzy, 0.0).rgb, vec3(1.0)) < 0.03) {
			continue;
		}
		vec3 w = textureLod(whirls, p * 0.21 + vec3(drift * 0.35, -drift * 0.5, 0.0), 0.0).rgb;
		vec3 q = p + (w - 0.5) * 0.55;
		vec3 c = textureLod(air, ((q - low) / size).xzy, 0.0).rgb;
		c = c * c * 8.0;
		float all = c.r + c.g + c.b;
		if (all < 0.004) {
			continue;
		}
		float thick = all * (0.45 + 1.1 * w.r);
		float stops = 1.0 - exp(-thick * part);
		vec3 colour = (c.r * vec3(0.16, 0.155, 0.15) + c.g * vec3(0.70, 0.63, 0.55) + c.b * vec3(0.93, 0.95, 0.97)) / all;
		// Deeper inside a thick cloud it is darker; the top catches the light.
		colour *= 0.72 + 0.35 * w.g - 0.18 * min(thick * 0.4, 1.0);
		seen += left * stops * colour;
		left *= 1.0 - stops;
		if (left < 0.02) {
			break;
		}
	}
	float cover = 1.0 - left;
	if (cover < 0.003) {
		discard;
	}
	ALBEDO = seen / cover;
	ALPHA = cover;
}
