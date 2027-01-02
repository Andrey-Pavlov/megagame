shader_type spatial;
// One person: every part turns and moves by itself, worked out by the graphics
// card. Small details (face, hands, boots, blood, bandages) are painted on by
// where a point was when the body was built.

// Per part: place (w: 1 when it exists) and turn, for the last two states.
uniform vec4 was[26];
uniform vec4 now[26];
uniform float near;
uniform vec3 side_colour : source_color;
uniform vec3 skin : source_color;
uniform vec3 hair : source_color;
// Skin without blood: 0 healthy, 1 white.
uniform float pale;
// Wounds: place and size; part (+ 0.5 when bound up).
uniform vec4 wounds[8];
uniform float wound_part[8];
uniform int wound_count;

varying vec3 built;
varying flat vec3 info;

vec3 turned(vec4 q, vec3 v) {
	vec3 t = 2.0 * cross(q.xyz, v);
	return v + q.w * t + cross(q.xyz, t);
}

void vertex() {
	int p = int(UV.x + 0.5) * 2;
	vec4 a = was[p + 1];
	vec4 b = now[p + 1];
	vec4 q = normalize(mix(dot(a, b) < 0.0 ? -a : a, b, near));
	built = VERTEX;
	info = vec3(UV.x, UV2);
	VERTEX = (mix(was[p].xyz, now[p].xyz, near) + turned(q, VERTEX)) * step(0.5, now[p].w) - MODEL_MATRIX[3].xyz;
	NORMAL = turned(q, NORMAL);
}

float rough(vec3 p) {
	vec3 i = floor(p);
	vec3 f = fract(p);
	f = f * f * (3.0 - 2.0 * f);
	vec2 k = i.xy + i.z * vec2(37.0, 17.0);
	vec4 h = fract(sin(vec4(dot(k, vec2(12.99, 78.23)), dot(k + vec2(1.0, 0.0), vec2(12.99, 78.23)), dot(k + vec2(0.0, 1.0), vec2(12.99, 78.23)), dot(k + vec2(1.0, 1.0), vec2(12.99, 78.23)))) * 43758.5);
	return mix(mix(h.x, h.y, f.x), mix(h.z, h.w, f.x), f.y);
}

void fragment() {
	vec3 c = pow(COLOR.rgb, vec3(2.2));
	int part = int(info.x + 0.5);
	bool old = info.y < 0.5;
	bool worn = info.z > 0.5;
	float shine = worn ? 0.55 : 0.85;
	if (old && !worn) {
		vec3 b = built;
		if (part == 2) {
			// A face: hair, eyes, brows, mouth.
			c = mix(skin, vec3(0.62, 0.60, 0.55), 0.75 * pale);
			float front = step(b.z, -0.045);
			if (b.y > 1.725 || b.z > 0.015 && b.y > 1.60) {
				c = hair * (0.8 + 0.4 * rough(b * 160.0));
			}
			vec2 e = vec2(abs(b.x) - 0.031, b.y - 1.660);
			if (front > 0.5) {
				float eye = length(e * vec2(1.0, 1.7));
				c = mix(c, vec3(0.75), step(eye, 0.0125));
				c = mix(c, vec3(0.03, 0.025, 0.02), step(length(e), 0.0058));
				c = mix(c, hair, step(abs(e.y - 0.019), 0.0035) * step(abs(e.x), 0.018));
				c = mix(c, vec3(0.30, 0.10, 0.08), step(abs(b.y - 1.602), 0.0045) * step(abs(b.x), 0.024));
			}
		} else if (part == 5 || part == 6) {
			c = b.y < 0.855 ? mix(skin, vec3(0.62, 0.60, 0.55), 0.75 * pale) : c;
		} else if (part >= 9) {
			c = b.y < 0.13 ? vec3(0.018, 0.015, 0.013) : c;
		} else if (part == 3 || part == 4) {
			c = abs(b.y - 1.29) < 0.030 ? side_colour : c;
		} else if (part == 0) {
			c = abs(b.y - 1.0) < 0.022 ? vec3(0.03, 0.025, 0.02) : c;
		}
		c *= 0.86 + 0.28 * rough(b * vec3(24.0, 9.0, 24.0));
	}
	float wet = old ? 0.0 : 0.6;
	for (int i = 0; i < wound_count; i++) {
		if (abs(float(part) - floor(wound_part[i])) > 0.5) {
			continue;
		}
		vec3 d = built - wounds[i].xyz;
		bool bound = fract(wound_part[i]) > 0.25;
		// Blood runs down.
		d.y *= d.y < 0.0 ? 0.42 : 1.1;
		float far = length(d) - wounds[i].w * (0.55 + 0.7 * rough(built * 42.0));
		if (bound && abs(built.y - wounds[i].y) < 0.036 && !worn) {
			vec3 cloth = vec3(0.62, 0.60, 0.53) * (0.85 + 0.15 * sin(built.y * 900.0));
			c = mix(cloth, vec3(0.30, 0.01, 0.008), smoothstep(0.05, 0.015, length(built - wounds[i].xyz)));
			wet = 0.0;
		} else if (far < 0.012) {
			float much = smoothstep(0.012, -0.012, far);
			c = mix(c, mix(vec3(0.30, 0.010, 0.008), vec3(0.17, 0.004, 0.004), much), much * (old ? 0.93 : 0.4));
			wet = max(wet, much);
		}
	}
	ALBEDO = c;
	ROUGHNESS = mix(shine, 0.22, wet);
	METALLIC = 0.0;
}
