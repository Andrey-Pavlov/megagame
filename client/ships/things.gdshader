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
// The straight plan: per room the way into the real room (3 numbers and a shift),
// the way out of the drawn one, and a turn.
uniform sampler2D ways : filter_nearest, repeat_disable;
uniform sampler2D room_of : filter_nearest, repeat_disable;
uniform float straight = 0.0;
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
	if (straight > 0.0) {
		int room = INSTANCE_ID < home_count ? int(round(texelFetch(room_of, ivec2(0, INSTANCE_ID), 0).r)) : -1;
		if (room < 0) {
			size *= 1.0 - straight;
		} else {
			vec4 m[7];
			for (int i = 0; i < 7; i++) {
				m[i] = texelFetch(ways, ivec2(i, room), 0);
			}
			vec3 inside = m[0].xyz * place.x + m[1].xyz * place.y + m[2].xyz * place.z + vec3(m[0].w, m[1].w, m[2].w);
			vec3 far = abs(inside);
			// Blown out of its room, or the room is gone.
			if (max(far.x, max(far.y, far.z)) > 0.8 || dot(m[6], m[6]) < 0.5) {
				size *= 1.0 - straight;
			} else {
				inside = clamp(inside, -0.5, 0.5);
				place.xyz = m[3].xyz * inside.x + m[4].xyz * inside.y + m[5].xyz * inside.z + vec3(m[3].w, m[4].w, m[5].w);
				vec4 q = m[6];
				turn = vec4(q.w * turn.xyz + turn.w * q.xyz + cross(q.xyz, turn.xyz), q.w * turn.w - dot(q.xyz, turn.xyz));
			}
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
