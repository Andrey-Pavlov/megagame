shader_type spatial;
render_mode cull_disabled;
// Torn plates and splinters. Each flies in a straight line and keeps turning,
// so the graphics card can work out where it is at any moment.

uniform sampler2D list : filter_nearest, repeat_disable;
uniform float now = 0.0;
varying flat vec3 paint;

void vertex() {
	vec4 a = texelFetch(list, ivec2(0, INSTANCE_ID), 0);
	vec4 b = texelFetch(list, ivec2(1, INSTANCE_ID), 0);
	vec4 c = texelFetch(list, ivec2(2, INSTANCE_ID), 0);
	vec4 d = texelFetch(list, ivec2(3, INSTANCE_ID), 0);
	vec4 e = texelFetch(list, ivec2(4, INSTANCE_ID), 0);
	float age = max(0.0, now - a.w);
	vec3 u = d.xyz;
	vec3 v = e.xyz;
	vec3 n = normalize(cross(u, v)) * sqrt(length(u) * length(v));
	vec3 p = u * VERTEX.x + n * VERTEX.y * b.w + v * VERTEX.z;
	float fast = length(c.xyz);
	if (fast > 1e-6) {
		vec3 k = c.xyz / fast;
		float turn = fast * age;
		p = p * cos(turn) + cross(k, p) * sin(turn) + k * dot(k, p) * (1.0 - cos(turn));
	}
	paint = vec3(c.w, d.w, e.w);
	VERTEX = a.xyz + b.xyz * age + p;
}

void fragment() {
	NORMAL = normalize(cross(dFdx(VERTEX), dFdy(VERTEX)));
	if (dot(NORMAL, VIEW) < 0.0) {
		NORMAL = -NORMAL;
	}
	ALBEDO = paint;
	METALLIC = 0.3;
	ROUGHNESS = 0.5;
}
