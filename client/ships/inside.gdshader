shader_type spatial;
render_mode unshaded, blend_mix, depth_draw_never, cull_disabled, shadows_disabled;
// A room as a glass box: a solid floor, walls one can look through, bright edges.

uniform float clock = 0.0;
uniform float quiet = 0.0;    // 1: pipes are shown, the rooms step back
varying flat vec4 look;    // fire, flags, share of the height, filled
varying flat vec3 size;
varying flat vec3 paint;
varying flat vec3 face;
varying vec3 spot;

void vertex() {
	look = INSTANCE_CUSTOM;
	paint = COLOR.rgb;
	size = vec3(length(MODEL_MATRIX[0].xyz), length(MODEL_MATRIX[1].xyz) * look.z, length(MODEL_MATRIX[2].xyz));
	face = NORMAL;
	spot = VERTEX + 0.5;
	VERTEX.y = spot.y * look.z - 0.5;
}

bool has(int bit) {
	return (int(look.y + 0.5) & bit) != 0;
}

float noise(vec2 p) {
	vec2 i = floor(p);
	vec2 f = fract(p);
	f = f * f * (3.0 - 2.0 * f);
	vec4 h = fract(sin(vec4(dot(i, vec2(12.9898, 78.233)), dot(i + vec2(1, 0), vec2(12.9898, 78.233)),
		dot(i + vec2(0, 1), vec2(12.9898, 78.233)), dot(i + vec2(1, 1), vec2(12.9898, 78.233)))) * 43758.5453);
	return mix(mix(h.x, h.y, f.x), mix(h.z, h.w, f.x), f.y);
}

void fragment() {
	bool chosen = has(1);
	bool over = has(2);
	bool shut = has(4);
	bool dark = has(8);
	bool hatch = has(16);
	bool moving = has(32);
	bool advised = has(64);
	bool silent = has(128);
	vec3 from_edge = min(spot, 1.0 - spot) * size;
	bool level = abs(face.y) > 0.5;
	if (level && spot.y > 0.5) {
		discard;
	}
	float near = level ? min(from_edge.x, from_edge.z) : min(from_edge.y, abs(face.x) > 0.5 ? from_edge.z : from_edge.x);
	float thin = fwidth(near);
	float beat = 0.5 + 0.5 * sin(clock * 6.0);
	vec3 colour = paint;
	float cover;
	if (level) {
		cover = 0.78;
		colour *= 0.62;
		if (dark) {
			colour *= step(0.5, fract((spot.x * size.x + spot.z * size.z) * 0.35)) * 0.5 + 0.5;
		}
	} else {
		cover = shut ? 0.30 : 0.09;
		if (shut) {
			colour = mix(colour, vec3(0.85, 0.95, 1.0), moving ? 0.3 * beat : 0.35);
		}
		if (spot.y < look.w) {
			cover = 0.45;
		}
	}
	// Flames that climb the walls.
	float fire = look.x;
	if (fire > 0.0) {
		float along = (abs(face.x) > 0.5 ? spot.z * size.z : spot.x * size.x) * 0.9;
		float lick = noise(vec2(along * 1.3, spot.y * 3.0 - clock * 3.5)) * 0.7 + noise(vec2(along * 3.1, spot.y * 6.0 - clock * 6.0)) * 0.3;
		float flame = level ? 0.55 + 0.45 * noise(spot.xz * size.xz * 0.6 + clock * 1.5) : smoothstep(spot.y * 0.9, spot.y * 0.9 + 0.35, lick * (0.55 + 0.6 * fire));
		colour = mix(colour, mix(vec3(1.0, 0.2, 0.02), vec3(1.0, 0.75, 0.2), flame * flame), flame);
		cover = max(cover, flame * (level ? 0.95 : 0.7));
	}
	if (!chosen && !over) {
		colour *= 1.0 - 0.55 * quiet;
	}
	float line = 1.0 - smoothstep(thin * 0.6, thin * 1.6, near);
	vec3 rim = mix(paint, vec3(1.0), 0.25);
	float rim_cover = 0.55 - 0.3 * quiet;
	if (silent) { rim = vec3(0.5, 0.5, 0.55); }
	if (hatch) { rim = vec3(1.0, 0.35, 0.85); rim_cover = 1.0; }
	if (shut) { rim = vec3(0.9, 0.97, 1.0); rim_cover = 0.9; }
	if (advised) { rim = vec3(0.45, 1.0, 0.6) * (0.6 + 0.6 * beat); rim_cover = 1.0; line = 1.0 - smoothstep(thin * 2.0, thin * 3.0, near); }
	if (over) { rim = vec3(1.0); rim_cover = 1.0; colour *= 1.25; }
	if (chosen) { rim = vec3(1.0, 0.86, 0.3); rim_cover = 1.0; line = 1.0 - smoothstep(thin * 2.2, thin * 3.2, near); colour *= 1.3; }
	ALBEDO = mix(colour, rim, line);
	ALPHA = mix(cover, rim_cover, line);
}
