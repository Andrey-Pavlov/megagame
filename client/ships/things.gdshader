shader_type spatial;
render_mode cull_disabled;
// Solid objects. The graphics card looks up where each one is and how it is turned.

uniform sampler2D now_list : filter_nearest, repeat_disable;
uniform sampler2D old_list : filter_nearest, repeat_disable;
uniform sampler2D kinds : filter_nearest, repeat_disable;
uniform sampler2D homes : filter_nearest, repeat_disable;
uniform int old_count = 0;
uniform int home_count = 0;
uniform float slide = 1.0;
uniform float cut_top = 1000.0;
uniform float cut_side = 1000.0;
// Seen through the walls only what is large counts, in calmer colours.
uniform float least = 0.0;
uniform float calm = 1.0;
varying flat vec3 paint;
varying vec3 spot;

vec3 turned(vec4 q, vec3 v) {
	return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v);
}

void vertex() {
	vec4 place = texelFetch(now_list, ivec2(0, INSTANCE_ID), 0);
	vec4 turn = texelFetch(now_list, ivec2(1, INSTANCE_ID), 0);
	if (INSTANCE_ID < old_count) {
		vec4 before = texelFetch(old_list, ivec2(1, INSTANCE_ID), 0);
		place.xyz = mix(texelFetch(old_list, ivec2(0, INSTANCE_ID), 0).xyz, place.xyz, slide);
		turn = normalize(mix(before * (dot(before, turn) < 0.0 ? -1.0 : 1.0), turn, slide));
	}
	int kind = int(place.w);
	vec3 size = texelFetch(kinds, ivec2(0, kind), 0).rgb;
	if (fract(place.w) > 0.25) {
		size *= vec3(0.6, 1.0, 0.15);
	}
	if (size.x * size.y * size.z < least) {
		size = vec3(0.0);
	}
	if (INSTANCE_ID < home_count) {
		vec3 home = texelFetch(homes, ivec2(0, INSTANCE_ID), 0).rgb;
		if (home.y > cut_top || home.z > cut_side) {
			size = vec3(0.0);
		}
	}
	paint = texelFetch(kinds, ivec2(1, kind), 0).rgb * calm;
	spot = VERTEX * 2.0;
	VERTEX = turned(turn, VERTEX * size) + place.xyz;
	NORMAL = turned(turn, NORMAL);
}

void fragment() {
	vec3 a = abs(spot);
	// Darker edges, so that a box reads as a box.
	float second = a.x + a.y + a.z - max(a.x, max(a.y, a.z)) - min(a.x, min(a.y, a.z));
	ALBEDO = paint * (second > 0.88 ? 0.45 : 1.0);
	EMISSION = paint * 0.10;
	ROUGHNESS = 0.7;
}
