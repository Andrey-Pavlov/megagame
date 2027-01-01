shader_type canvas_item;
// Seeing double after a blow or a blast. Only drawn while that lasts.

uniform sampler2D screen : hint_screen_texture, filter_linear;
uniform float much = 0.0;

void fragment() {
	vec2 d = vec2(sin(TIME * 2.3), cos(TIME * 1.7) * 0.5) * 0.016 * much;
	vec3 a = texture(screen, SCREEN_UV + d).rgb;
	vec3 b = texture(screen, SCREEN_UV - d).rgb;
	vec3 e = texture(screen, SCREEN_UV + d.yx * 0.7).rgb;
	COLOR = vec4((a + b + e) / 3.0 * (1.0 - 0.15 * much), 1.0);
}
