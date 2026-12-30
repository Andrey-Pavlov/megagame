shader_type spatial;
render_mode cull_disabled, world_vertex_coords;
#include "bend.gdshaderinc"

varying flat vec4 look;

void vertex() {
	look = bend(VERTEX, NORMAL, UV);
}

void fragment() {
	ALBEDO = look.rgb;
	ROUGHNESS = look.a;
	SPECULAR = 0.6;
	NORMAL = FRONT_FACING ? NORMAL : -NORMAL;
}
