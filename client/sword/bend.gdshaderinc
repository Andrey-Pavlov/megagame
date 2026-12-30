// Bends solid parts along with the box they lie in. The simulation sends eight
// corners for each box; the graphics card does the rest.
uniform sampler2D corners : filter_nearest, repeat_disable;
// Colours and roughness for each material: worn outside and fresh cut face.
uniform vec4 looks[128];

vec4 bend(inout vec3 at, inout vec3 way, vec2 code) {
	int row = int(code.x + 0.5);
	vec3 c[8];
	for (int n = 0; n < 8; n++) {
		c[n] = texelFetch(corners, ivec2(n, row), 0).xyz;
	}
	vec3 p = at;
	vec3 x00 = mix(c[0], c[1], p.x);
	vec3 x10 = mix(c[2], c[3], p.x);
	vec3 x01 = mix(c[4], c[5], p.x);
	vec3 x11 = mix(c[6], c[7], p.x);
	vec3 y0 = mix(x00, x10, p.y);
	vec3 y1 = mix(x01, x11, p.y);
	vec3 dx = mix(mix(c[1] - c[0], c[3] - c[2], p.y), mix(c[5] - c[4], c[7] - c[6], p.y), p.z);
	vec3 dy = mix(x10 - x00, x11 - x01, p.z);
	vec3 dz = y1 - y0;
	at = mix(y0, y1, p.z);
	vec3 n = cross(dy, dz) * way.x + cross(dz, dx) * way.y + cross(dx, dy) * way.z;
	way = normalize(n + vec3(0.0, 1e-9, 0.0));
	return looks[int(code.y + 0.5)];
}
