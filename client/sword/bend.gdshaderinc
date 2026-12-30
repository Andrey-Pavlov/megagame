// Bends solid parts along with the box they lie in. The simulation sends eight
// corners for each box; the graphics card does the rest.
uniform sampler2D corners : filter_nearest, repeat_disable;
// Colours and roughness for each material: worn outside and fresh cut face.
uniform vec4 looks[128];

vec4 bend(inout vec3 at, vec2 code) {
	// Every surface is flat, so its direction follows from the drawn surface itself.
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
	at = mix(y0, y1, p.z);
	return looks[int(code.y + 0.5)];
}

// The direction of the flat surface that is drawn here, towards the eye.
vec3 facing(vec3 at, vec3 eye) {
	vec3 n = normalize(cross(dFdx(at), dFdy(at)));
	return dot(n, eye) < 0.0 ? -n : n;
}
