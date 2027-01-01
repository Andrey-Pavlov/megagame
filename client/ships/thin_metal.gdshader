shader_type spatial;
render_mode cull_disabled;
// Draws thin metal straight from the simulation's list of corners. The graphics
// card looks up where each corner is, so the processor has almost nothing to do.

uniform sampler2D now_points : filter_nearest, repeat_disable;
uniform sampler2D old_points : filter_nearest, repeat_disable;
uniform sampler2D corners : filter_nearest, repeat_disable;
uniform sampler2D rooms : filter_nearest, repeat_disable;
uniform float slide = 1.0;
uniform int old_count = 0;
uniform vec3 paint : source_color = vec3(0.5);
uniform vec3 stripe : source_color = vec3(0.7, 0.2, 0.1);
uniform float cut_top = 1000.0;
uniform float cut_side = 1000.0;
uniform bool show_air = false;
uniform bool can = false;
uniform float clock = 0.0;
// Four holes per plate: place on the plate, radius in metres, time.
uniform sampler2D holes : filter_nearest, repeat_disable;
uniform bool pierced = false;
uniform float at_time = 0.0;

varying flat ivec2 shot;  // plate, has holes
varying flat vec2 measure;

varying flat vec4 seen;   // pressure, oxygen, kelvin, fire of the room we look at
varying flat vec4 seen2;  // smoke, lit, filled, squeezed
varying flat vec4 kind;   // metal, part, inside or outside, bent
varying vec3 home;
varying vec2 patch;
varying vec3 world;
varying flat vec4 lamp;   // the room behind the window: lit, fire, pressure

vec3 point_of(int joint) {
	ivec2 at = ivec2(joint & 255, joint >> 8);
	vec3 now = texelFetch(now_points, at, 0).rgb;
	return joint < old_count ? mix(texelFetch(old_points, at, 0).rgb, now, slide) : now;
}

void vertex() {
	int plate = int(UV.x + 0.5);
	int corner = int(UV.y + 0.5);
	ivec4 four = ivec4(texelFetch(corners, ivec2(plate & 255, plate >> 8), 0));
	home = VERTEX;
	shot = ivec2(plate, 0);
	if (pierced) {
		shot.y = texelFetch(holes, ivec2((plate & 63) * 4, plate >> 6), 0).z > 0.0 ? 1 : 0;
	}
	patch = UV2;
	if (four.x < 0) {
		VERTEX = vec3(0.0);
	} else {
		vec3 p[4] = { point_of(four.x), point_of(four.y), point_of(four.z), point_of(four.w) };
		VERTEX = p[corner];
		world = VERTEX;
		vec3 across = p[2] - p[0];
		vec3 other = p[3] - p[1];
		NORMAL = normalize(cross(across, other) + vec3(0.0, 1e-9, 0.0));
		measure = vec2(distance(p[0], p[1]), distance(p[0], p[3]));
		float bent = max(abs(length(across) / CUSTOM1.x - 1.0), abs(length(other) / CUSTOM1.y - 1.0));
		bool front = dot(NORMAL, CAMERA_POSITION_WORLD - (p[0] + p[2]) * 0.5) > 0.0;
		int room = int(front ? CUSTOM0.z : CUSTOM0.w);
		int behind = int(front ? CUSTOM0.w : CUSTOM0.z);
		kind = vec4(CUSTOM0.xy, room > 65000 ? 0.0 : 1.0, bent);
		if (!front) {
			NORMAL = -NORMAL;
		}
		seen = room > 65000 ? vec4(0.0) : texelFetch(rooms, ivec2(0, room), 0);
		seen2 = room > 65000 ? vec4(0.0) : texelFetch(rooms, ivec2(1, room), 0);
		lamp = vec4(0.0);
		if (behind <= 65000) {
			vec4 a = texelFetch(rooms, ivec2(0, behind), 0);
			lamp = vec4(texelFetch(rooms, ivec2(1, behind), 0).y, a.w, a.x, a.z);
		}
	}
}

float noise(vec2 p) {
	return fract(sin(dot(floor(p), vec2(12.9898, 78.233))) * 43758.5453);
}

void fragment() {
	if (home.y > cut_top || home.z > cut_side) {
		discard;
	}
	NORMAL = normalize(cross(dFdx(VERTEX), dFdy(VERTEX)));
	if (dot(NORMAL, VIEW) < 0.0) {
		NORMAL = -NORMAL;
	}
	float bare = smoothstep(0.02, 0.16, kind.w);
	vec3 upright = normalize(cross(dFdx(home), dFdy(home)));
	vec2 edge = abs(patch - 0.5) * 2.0;
	float seam = smoothstep(0.93, 0.99, max(edge.x, edge.y));
	METALLIC = 0.35;
	float scorch = 0.0;
	float rim = 0.0;
	if (shot.y > 0) {
		for (int n = 0; n < 4; n++) {
			vec4 h = texelFetch(holes, ivec2((shot.x & 63) * 4 + n, shot.x >> 6), 0);
			if (h.z <= 0.0) {
				break;
			}
			vec2 off = (patch - h.xy) * measure;
			float a = atan(off.y, off.x);
			float far = length(off) / (h.z * (1.0 + 0.18 * sin(a * 5.0 + h.x * 40.0) + 0.1 * sin(a * 9.0 + h.y * 70.0)));
			if (far < 1.0) {
				discard;
			}
			scorch = max(scorch, 1.0 - smoothstep(1.2, 4.0, far));
			rim = max(rim, (1.0 - smoothstep(1.0, 2.2, far)) * exp(-max(at_time - h.w, 0.0) * 1.3));
		}
	}
	ROUGHNESS = 0.55;
	float flicker = 0.75 + 0.25 * sin(clock * 9.0 + home.x * 0.7 + home.z);
	if (can) {
		float band = step(abs(home.y), 0.022) * step(0.0, home.x);
		vec3 outer = kind.w < 9.0 && abs(home.y) < 0.058 ? mix(paint, stripe, band) : vec3(0.75);
		ALBEDO = kind.z < 0.5 ? mix(outer, vec3(0.8), bare * 0.7) : vec3(0.86, 0.85, 0.82);
		METALLIC = 0.6;
		ROUGHNESS = 0.3;
		EMISSION = kind.z * vec3(1.0, 0.55, 0.2) * clamp((seen.z - 700.0) / 1500.0, 0.0, 1.0) * clamp(seen.x, 0.0, 1.0) * 2.0;
	} else if (kind.z < 0.5) {
		vec3 colour = paint * (0.86 + 0.2 * noise(vec2(home.x, home.y + home.z) * 0.5));
		colour = mix(colour, stripe, step(abs(home.x - 26.0), 1.0) + step(abs(home.x + 38.0), 0.5));
		colour = mix(colour, vec3(0.34, 0.31, 0.29), bare);
		ALBEDO = colour * (1.0 - 0.45 * seam);
		if (kind.x > 3.5 && kind.x < 4.5) {
			// Ceramic belt: pale tiles.
			vec2 tile = abs(fract(patch * 3.0) - 0.5);
			ALBEDO = vec3(0.72, 0.69, 0.62) * (max(tile.x, tile.y) > 0.45 ? 0.6 : 1.0);
		}
		// Small lit windows where people live and the power is on.
		vec2 pane = fract(patch * vec2(2.0, 1.0)) - vec2(0.5, 0.58);
		bool glass = kind.x > 5.5 && kind.x < 6.5;
		if (kind.x > 6.5 && kind.x < 7.5) {
			// Solar cells: dark blue with thin silver lines.
			vec2 cell = abs(fract(patch * 4.0) - 0.5);
			ALBEDO = max(cell.x, cell.y) > 0.46 ? vec3(0.5, 0.55, 0.62) : vec3(0.03, 0.06, 0.2);
			ROUGHNESS = 0.2;
		} else if (kind.x > 7.5) {
			// Gold-coloured cloth.
			ALBEDO = vec3(0.8, 0.52, 0.14) * (0.8 + 0.3 * noise(patch * 14.0));
			METALLIC = 0.1;
			ROUGHNESS = 0.9;
		} else if (kind.y > 2.5) {
			// Radiators: pale, with pipes.
			ALBEDO = vec3(0.75, 0.77, 0.78) * (abs(fract(patch.x * 5.0) - 0.5) > 0.38 ? 0.55 : 1.0);
		}
		bool window = kind.y < 0.5 && !(kind.x > 3.5 && kind.x < 4.5) && home.y > -3.0 && home.y < 8.5 && abs(upright.y) < 0.6 && abs(pane.x) < 0.13 && abs(pane.y) < 0.09 && abs(home.z) > 5.0;
		if (glass) {
			ALBEDO = vec3(0.05, 0.08, 0.1);
			ROUGHNESS = 0.1;
			window = edge.x < 0.92 && edge.y < 0.8;
		}
		if (window && bare < 0.5) {
			ALBEDO *= 0.2;
			EMISSION = lamp.x * vec3(1.0, 0.86, 0.6) * (glass ? 0.7 : 1.1) + vec3(1.0, 0.35, 0.06) * min(lamp.y / 60.0, 1.0) * 2.0 * flicker;
		}
		EMISSION += vec3(1.0, 0.22, 0.03) * clamp((lamp.w - 900.0) / 2500.0, 0.0, 0.7) * step(1.0, lamp.y);
	} else {
		vec3 wall = kind.y > 1.5 ? vec3(0.62, 0.66, 0.68) : (kind.y > 0.5 ? vec3(0.36, 0.38, 0.4) : vec3(0.5, 0.52, 0.52));
		if (kind.x > 0.5 && kind.x < 1.5) wall = vec3(0.42, 0.34, 0.30);
		if (kind.x > 1.5 && kind.x < 2.5) wall = vec3(0.74, 0.76, 0.74);
		if (kind.x > 2.5 && kind.x < 3.5) wall = vec3(0.46, 0.52, 0.62);
		wall = mix(wall, vec3(0.3, 0.27, 0.25), bare) * (1.0 - 0.4 * seam);
		float soot = clamp(1.0 - seen2.x * 6.0, 0.15, 1.0);
		float air = clamp(seen.x, 0.0, 1.0);
		vec3 light = seen2.y * vec3(1.0, 0.93, 0.8) * 0.5 + vec3(0.03, 0.04, 0.06);
		vec3 fire = vec3(1.0, 0.38, 0.07) * (min(seen.w / 40.0, 1.0) * 1.7 * flicker + clamp((seen.z - 600.0) / 1800.0, 0.0, 1.0) * air);
		if (show_air) {
			vec3 good = mix(vec3(0.02, 0.03, 0.10), vec3(0.15, 0.6, 0.85), air);
			good = mix(good, vec3(0.9, 0.75, 0.1), clamp((seen.x - 1.6) / 4.0, 0.0, 1.0));
			good = mix(good, vec3(0.95, 0.2, 0.05), clamp((seen.z - 330.0) / 500.0, 0.0, 1.0) * step(0.02, air));
			wall *= 0.2;
			light = vec3(0.0);
			fire = good * (0.75 - 0.35 * seam);
		}
		ALBEDO = wall * 0.45;
		EMISSION = wall * light * soot + fire;
	}
	ALBEDO *= 1.0 - 0.75 * scorch;
	EMISSION = EMISSION * (1.0 - 0.6 * scorch) + vec3(1.0, 0.42, 0.1) * rim * 2.5;
#ifdef GLASS
	// Only what matters stays: the outline, bent metal and the rims of holes.
	if (kind.z > 0.5 && kind.w < 0.05) {
		discard;
	}
	float slant = 1.0 - abs(dot(NORMAL, VIEW));
	vec3 tint = kind.y > 2.5 ? vec3(0.16, 0.3, 0.42) * 0.35 : vec3(0.16, 0.36, 0.5) * (0.06 + 0.45 * slant * slant * slant);
	tint += vec3(0.9, 0.35, 0.12) * bare * (kind.z < 0.5 ? 0.35 : 0.12);
	ALBEDO = tint + vec3(1.0, 0.45, 0.1) * rim;
	EMISSION = vec3(0.0);
	ALPHA = 1.0;
#endif
}
