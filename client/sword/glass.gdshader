shader_type spatial;
render_mode cull_disabled, world_vertex_coords, depth_draw_never;
#include "bend.gdshaderinc"

varying flat vec4 look;

void vertex() {
	look = bend(VERTEX, NORMAL, UV);
}

void fragment() {
	ALBEDO = look.rgb;
	ROUGHNESS = 0.08;
	SPECULAR = 0.8;
	ALPHA = look.a;
}
