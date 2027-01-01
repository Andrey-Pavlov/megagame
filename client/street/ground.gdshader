shader_type spatial;
render_mode diffuse_lambert;
// The ground: open where an explosion dug a hole, and dirty around it.

uniform vec3 colour : source_color;
uniform sampler2D dug : filter_linear, repeat_disable;
uniform vec4 field;   // lowest corner x z, size x z
uniform float slabs = 0.0;

varying vec3 at;

void vertex() {
	at = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
	vec2 uv = (at.xz - field.xy) / field.zw;
	vec2 d = vec2(0.0);
	if (uv.x > 0.0 && uv.y > 0.0 && uv.x < 1.0 && uv.y < 1.0) {
		d = texture(dug, uv).rg;
	}
	if (d.r > 0.5) {
		discard;
	}
	vec3 c = colour;
	float h = fract(sin(dot(floor(at.xz * 14.0), vec2(12.9898, 78.233))) * 43758.5);
	c *= 0.98 + 0.04 * h;
	if (slabs > 0.0) {
		// Paving stones, fading out where they would flicker.
		vec2 s = abs(fract(at.xz / slabs) - 0.5);
		vec2 w = fwidth(at.xz / slabs);
		float line = max(smoothstep(0.5 - 0.02 - w.x, 0.5, s.x), smoothstep(0.5 - 0.02 - w.y, 0.5, s.y));
		vec2 id = floor(at.xz / slabs);
		c *= (0.94 + 0.10 * fract(sin(dot(id, vec2(41.3, 17.7))) * 9137.0)) * (1.0 - 0.35 * line * clamp(1.0 - 4.0 * max(w.x, w.y), 0.0, 1.0));
	}
	ALBEDO = mix(c, vec3(0.055, 0.042, 0.030), clamp(d.g * (0.7 + 0.5 * h), 0.0, 1.0));
	ROUGHNESS = 0.95;
}
