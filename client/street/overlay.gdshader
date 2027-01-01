shader_type canvas_item;
// What the player's own eyes still see: blood and dirt on the face, a lost eye,
// and the dark that comes with blood loss.

uniform float smeared = 0.0;
uniform float dark = 0.0;     // 0 well, 1 nearly gone
uniform float pain = 0.0;
uniform float sight = 1.0;    // 1 both eyes, 0.5 one, 0 none
uniform vec2 luck = vec2(0.0);
uniform float wide = 1.78;

float soft(vec2 p) {
	vec2 i = floor(p);
	vec2 f = fract(p);
	f = f * f * (3.0 - 2.0 * f);
	vec4 h = fract(sin(vec4(dot(i, vec2(12.99, 78.23)), dot(i + vec2(1.0, 0.0), vec2(12.99, 78.23)), dot(i + vec2(0.0, 1.0), vec2(12.99, 78.23)), dot(i + vec2(1.0, 1.0), vec2(12.99, 78.23)))) * 43758.5);
	return mix(mix(h.x, h.y, f.x), mix(h.z, h.w, f.x), f.y);
}

void fragment() {
	vec2 p = (UV - 0.5) * vec2(wide, 1.0);
	float r = length(p);
	// Edges close in with every heartbeat.
	float beat = 0.5 + 0.5 * sin(TIME * (5.0 + 4.0 * pain));
	float tunnel = smoothstep(mix(1.05, 0.10, dark), mix(1.35, 0.55, dark), r + 0.05 * beat * dark);
	vec3 c = vec3(0.0);
	float a = tunnel * clamp(dark * 1.6, 0.0, 1.0);
	float red = pain * 0.30 * smoothstep(0.45, 1.0, r) * (0.6 + 0.4 * beat);
	c = mix(c, vec3(0.45, 0.02, 0.01), red / max(red + a, 0.001));
	a = max(a, red);
	if (smeared > 0.01) {
		vec2 q = p * 3.0 + luck;
		q.y -= soft(vec2(p.x * 9.0, 1.0)) * 1.3 * smeared;
		float n = soft(q) * 0.6 + soft(q * 2.7) * 0.28 + soft(q * 7.0) * 0.12;
		float wet = smoothstep(0.0, 0.13, n - (0.92 - 0.75 * smeared));
		float film = smeared * 0.35;
		float now = max(wet * 0.93, film);
		vec3 mess = mix(vec3(0.20, 0.09, 0.06), vec3(0.17, 0.012, 0.01), wet) * (0.7 + 0.6 * n);
		c = mix(c, mess, now);
		a = a + now * (1.0 - a);
	}
	if (sight < 0.99) {
		// The left eye goes first: that half is lost, and the depth with it.
		float edge = 0.18 * (soft(vec2(UV.y * 5.0, 3.0)) - 0.5);
		float lost = sight > 0.25 ? smoothstep(0.56, 0.36, UV.x + edge) * (1.0 - sight) * 2.0 : 0.985;
		c = mix(c, vec3(0.05, 0.004, 0.004), lost);
		a = max(a, lost);
	}
	COLOR = vec4(c, a);
}
