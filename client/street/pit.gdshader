shader_type spatial;
render_mode blend_mix, diffuse_lambert, depth_draw_never;
// A small pit that a bullet or fragment left in the ground.

void fragment() {
	vec2 p = (UV - 0.5) * 2.0;
	float far = length(p) + 0.12 * sin(atan(p.y, p.x) * 5.0);
	ALBEDO = mix(COLOR.rgb * 0.35, COLOR.rgb, smoothstep(0.15, 0.6, far));
	ALPHA = smoothstep(1.0, 0.7, far);
	ROUGHNESS = 1.0;
}
