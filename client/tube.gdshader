shader_type spatial;
render_mode cull_disabled, depth_draw_never;
// Bends a plain tube into the cavity. Each pixel of `slices` is one slice of
// gel: red = height of the path, then cut, open and widest radius.
uniform sampler2D slices : filter_nearest, repeat_disable;
uniform int channel = 2;
uniform float slice_size = 0.005;
uniform vec2 half_block = vec2(0.1);
uniform vec4 colour : source_color = vec4(1.0);
uniform float glow = 0.0;

void vertex() {
	vec4 s = texelFetch(slices, ivec2(int(VERTEX.x), 0), 0);
	vec2 round_dir = VERTEX.yz;
	vec2 side = vec2(s.r, 0.0) + round_dir * s[channel];
	VERTEX = vec3((VERTEX.x + 0.5) * slice_size, clamp(side, -half_block, half_block));
	NORMAL = vec3(0.0, round_dir);
}

void fragment() {
	ALBEDO = colour.rgb;
	ALPHA = colour.a;
	ROUGHNESS = 0.5;
	EMISSION = colour.rgb * glow;
}
