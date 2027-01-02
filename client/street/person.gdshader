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
// How this body differs from the average one that the painting is made for: length,
// girth, metres further out at the shoulders, size of the head.
uniform vec4 build = vec4(1.0, 1.0, 0.0, 1.0);
// Lowest height of the sleeves; beard (0 none, 1 stubble, 2 full, 3 moustache);
// face (0 bare, 1 covered, 2 painted); glasses.
uniform vec4 look = vec4(0.86, 0.0, 0.0, 0.0);
// Pattern of the clothes: size of the spots, how different they are, gloves, knee pads.
uniform vec4 wear = vec4(9.0, 0.0, 0.0, 0.0);
uniform vec3 spots : source_color = vec3(0.3);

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

// Where this point would be on the average body.
vec3 average(vec3 p, int part) {
	if (part == 2) {
		float neck = 0.08 + 1.39 * build.x;
		return vec3(p.x / build.w, 1.47 + (p.y - neck) / build.w, p.z / build.w);
	}
	return vec3(p.x, p.y < 0.08 ? p.y : 0.08 + (p.y - 0.08) / build.x, p.z / build.y);
}

void fragment() {
	vec3 c = pow(COLOR.rgb, vec3(2.2));
	int part = int(info.x + 0.5);
	bool old = info.y < 0.5;
	bool worn = info.z > 0.5;
	float shine = worn ? 0.55 : 0.85;
	vec3 flesh = mix(skin, vec3(0.62, 0.60, 0.55), 0.75 * pale);
	if (old && !worn) {
		vec3 b = average(built, part);
		// Spots of camouflage, big ones with small ones in them.
		if (part != 2 && wear.y > 0.0) {
			float s = 0.65 * rough(b * wear.x) + 0.35 * rough(b * wear.x * 2.7 + 7.0);
			c = mix(c, spots, wear.y * smoothstep(0.49, 0.53, s));
			c = mix(c, c * 0.35, wear.y * smoothstep(0.60, 0.63, rough(b * wear.x * 1.3 + 31.0)));
		}
		if (part == 2) {
			// A face: hair, eyes, brows, mouth, beard, paint.
			c = flesh;
			float front = step(b.z, -0.045);
			float side = abs(b.x);
			bool scalp = b.y > 1.728 || b.z > 0.012 && b.y > 1.60 && !(side > 0.07 && b.y < 1.66);
			if (scalp) {
				c = hair * (0.8 + 0.4 * rough(b * 160.0));
			}
			float jaw = smoothstep(1.632, 1.618, b.y + 0.35 * max(b.z + 0.03, 0.0)) * step(1.548, b.y) * step(b.z, 0.015);
			float lip = step(abs(b.y - 1.616), 0.006) * step(side, 0.030) * front;
			float hairy = look.y > 2.5 ? lip : max(jaw, lip) * (look.y > 1.5 ? 0.95 : look.y > 0.5 ? 0.35 : 0.0);
			if (front > 0.5) {
				vec2 e = vec2(side - 0.031, b.y - 1.660);
				float eye = length(e * vec2(1.0, 1.9));
				// The hollows around the eyes and under the cheeks.
				c *= 1.0 - 0.22 * smoothstep(0.030, 0.008, length(e * vec2(0.8, 1.2)));
				c *= 1.0 - 0.12 * smoothstep(0.020, 0.0, abs(length(vec2(side - 0.045, b.y - 1.605)) - 0.012));
				c = mix(c, vec3(0.70, 0.68, 0.66), step(eye, 0.0115));
				c = mix(c, vec3(0.03, 0.025, 0.02), step(length(e), 0.0054));
				c = mix(c, hair, step(abs(e.y - 0.018 - 0.1 * e.x), 0.0032) * step(abs(e.x), 0.017));
			}
			c = mix(c, hair * (0.7 + 0.5 * rough(b * 240.0)), hairy);
			c = mix(c, vec3(0.34, 0.13, 0.10), front * step(abs(b.y - 1.602), 0.0042) * step(side, 0.023));
			if (look.z > 1.5 && !scalp) {
				c = mix(c, vec3(0.03, 0.04, 0.02), 0.8 * smoothstep(0.50, 0.55, rough(vec3(b.x * 18.0 + b.y * 30.0, b.y * 34.0, 3.0))));
			} else if (look.z > 0.5 && (b.y < 1.637 || scalp || b.z > -0.03)) {
				c = vec3(0.030, 0.032, 0.030) * (0.8 + 0.5 * rough(b * 300.0));
			}
			if (look.w > 0.5 && b.z < 0.0 && abs(b.y - 1.660) < 0.018 && (side > 0.006 || b.y > 1.664)) {
				c = b.z < -0.05 ? vec3(0.012, 0.014, 0.018) : vec3(0.02);
				shine = 0.12;
			}
		} else if (part == 5 || part == 6) {
			c = b.y < max(look.x, 0.855) ? flesh : c;
			if (wear.z > 0.5 && b.y < 0.88) {
				c = vec3(0.035, 0.032, 0.028);
			}
			// Four fingers closed to a fist, and the thumb over them.
			if (b.y < 0.858) {
				float gap = abs(mod(b.z + 0.021, 0.021) - 0.0105);
				c *= 1.0 - 0.55 * smoothstep(0.0035, 0.0005, 0.0105 - gap) * step(b.y, 0.822);
				c *= 1.0 - 0.45 * smoothstep(0.003, 0.0005, abs(b.y - 0.826 - 0.25 * b.z));
			}
		} else if (part >= 9) {
			c = b.y < 0.15 ? vec3(0.022, 0.018, 0.014) * (wear.z > 0.5 ? 1.0 : 2.4) : c;
			if (wear.w > 0.5 && part < 11 && b.y > 0.40 && b.z < -0.01) {
				c = vec3(0.025);
				shine = 0.6;
			}
		} else if (part == 3 || part == 4) {
			c = b.y < look.x ? flesh : abs(b.y - 1.30) < 0.026 ? side_colour : c;
		} else if (part == 0) {
			c = abs(b.y - 0.99) < 0.020 ? vec3(0.03, 0.025, 0.02) : c;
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
