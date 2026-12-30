shader_type spatial;
render_mode cull_disabled, world_vertex_coords;
#include "bend.gdshaderinc"

varying flat vec4 look;

void vertex() {
	look = bend(VERTEX, UV);
}

void fragment() {
	ALBEDO = look.rgb;
	// Above one: bare metal.
	METALLIC = 0.55 * step(1.0, look.a);
	ROUGHNESS = fract(look.a) ;
	SPECULAR = 0.5;
	NORMAL = facing(VERTEX, VIEW);
}
