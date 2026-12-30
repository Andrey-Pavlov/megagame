shader_type spatial;
render_mode cull_back;
// Colours a building piece by material. COLOR.r = material number, COLOR.g = 1
// on cut faces. The pattern sticks to the piece, because it uses the place
// where the piece was built.

// "See inside": nothing is drawn close to the line from the camera to the car.
uniform bool see_inside = false;
uniform vec3 eye;
uniform vec3 car;

varying vec3 spot;
varying vec3 face;
varying vec3 world;

float noise(vec3 p) {
	return fract(sin(dot(floor(p), vec3(12.99, 78.23, 37.72))) * 43758.55);
}

void vertex() {
	spot = VERTEX;
	face = NORMAL;
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
	if (see_inside) {
		vec3 line = car - eye;
		float along = dot(world - eye, line) / dot(line, line);
		if (along < 0.88 && length(world - eye - line * along) < 2.9 * along + 0.3) {
			discard;
		}
	}
	int kind = int(COLOR.r * 255.0 + 0.5);
	bool raw = COLOR.g > 0.5;
	vec3 n = abs(face);
	vec2 p = n.x > n.z ? vec2(spot.z, spot.y) : vec2(spot.x, spot.y);
	bool flat_side = n.y > 0.75;
	if (flat_side) {
		p = spot.xz;
	}
	// Lines fade out far away, where they would only flicker.
	float near = clamp(1.6 - length(fwidth(p)) * 45.0, 0.0, 1.0);
	vec3 c;
	float rough = 0.9;
	if (kind == 0) { // brick
		float row = floor(p.y / 0.075);
		vec2 b = vec2(p.x / 0.22 + 0.5 * mod(row, 2.0), p.y / 0.075);
		vec2 f = fract(b);
		float line = step(f.x, 0.05) + step(f.y, 0.14);
		c = mix(vec3(0.60, 0.33, 0.26), vec3(0.72, 0.43, 0.33), noise(vec3(floor(b), 1.0)) * near + 0.5 * (1.0 - near));
		c = mix(c, vec3(0.74, 0.70, 0.64), min(line, 1.0) * near * 0.85);
		if (raw) {
			c = mix(vec3(0.80, 0.50, 0.37), vec3(0.68, 0.40, 0.29), noise(spot * 40.0));
		}
	} else if (kind == 1) { // concrete
		c = vec3(0.60, 0.60, 0.58) * (0.93 + 0.1 * noise(spot * 30.0) * near);
	} else if (kind == 2) { // curbstone
		float joint = step(fract(spot.z), 0.02) * near;
		c = mix(vec3(0.80, 0.80, 0.77), vec3(0.4), joint) * (0.93 + 0.1 * noise(spot * 60.0) * near);
	} else if (kind == 3) { // timber
		float board = floor(spot.z / 0.14);
		c = mix(vec3(0.66, 0.47, 0.28), vec3(0.76, 0.57, 0.36), noise(vec3(board, 2.0, 5.0)));
		if (flat_side) {
			c *= 1.0 - 0.4 * step(fract(spot.z / 0.14), 0.06) * near;
		}
		if (raw) {
			c = vec3(0.90, 0.74, 0.50);
		}
	} else { // roof tiles
		float row = floor(spot.y / 0.12);
		float wave = 0.5 + 0.5 * sin(spot.z * 28.0);
		c = mix(vec3(0.27, 0.29, 0.33), vec3(0.36, 0.38, 0.43), wave * near + 0.5 * (1.0 - near));
		c *= 1.0 - 0.35 * step(fract(spot.y / 0.12), 0.18) * near;
		if (raw) {
			c = vec3(0.55, 0.45, 0.38);
		}
		rough = 0.7;
	}
	ALBEDO = c * c;
	ROUGHNESS = rough;
	SPECULAR = 0.2;
}
