shader_type spatial;
render_mode cull_disabled, diffuse_burley;
// Cloth with holes: whatever is painted black in the picture is not there.

uniform vec4 colour : source_color = vec4(1.0);
uniform sampler2D holes : filter_linear, repeat_disable;

void fragment() {
	float left = texture(holes, UV).r;
	if (left < 0.5) {
		discard;
	}
	// A fine weave, and frayed dark edges around holes.
	float weave = 0.94 + 0.06 * sin(UV.x * 900.0) * sin(UV.y * 1100.0) * clamp(1.0 - length(fwidth(UV)) * 200.0, 0.0, 1.0);
	ALBEDO = colour.rgb * weave * mix(0.45, 1.0, smoothstep(0.5, 0.95, left));
	ROUGHNESS = 0.95;
	SPECULAR = 0.1;
	// Thin cloth lets some light through.
	BACKLIGHT = colour.rgb * 0.25;
}
