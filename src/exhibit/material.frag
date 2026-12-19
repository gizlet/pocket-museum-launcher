uniform sampler2D atlas;
uniform sampler2D artwork;
uniform sampler2D lettering;
uniform vec4 plastic; // rgb dye and lacquer strength

in highp vec2 uv;
in mediump vec4 surface;
in mediump vec4 light;
in highp vec2 boardUV;
in mediump float brightness;
out vec4 pixel;

void main() {
    vec3 color;
    float alpha = 1.;
    if (surface.w < 1.5) {
        vec4 sampleColor = texture(atlas, uv);
        vec3 raw = sampleColor.rgb;
        // Only neutral parts take the dye. Leave gold leaf, contacts and
        // the ivory archive paper in their original printed colours.
        float chroma = max(max(raw.r, raw.g), raw.b) - min(min(raw.r, raw.g), raw.b);
        float dye = 1. - smoothstep(.024, .095, chroma);
        color = mix(raw, raw * plastic.rgb, dye);
        if (surface.w > .5) {
            highp vec2 board = (vec2(1284., 0.) + clamp(boardUV, .01, .99) * vec2(600.,684.)) / vec2(1884., 768.);
            vec3 circuitry = texture(atlas, board).rgb;
            color = mix(circuitry * (.38 + .62 * plastic.rgb), color, sampleColor.a);
        }
    } else if (surface.w < 2.5) {
        vec4 cover = texture(artwork, uv);
        color = mix(vec3(.085, .16, .17), cover.rgb, cover.a);
        float shade = smoothstep(.47, .99, surface.y) * surface.z;
        color = mix(color, vec3(.021,.027,.067), shade);
    } else {
        color = surface.rgb;
        alpha = texture(lettering, uv).a;
    }
    float glint = (1. - smoothstep(.018, .148, abs(light.w))) * plastic.w;
    color = color * light.x + vec3(1., .90, .73) * (light.y + glint) + vec3(.72, .85, 1.) * light.z;
    float grey = dot(color, vec3(.25, .64, .11));
    pixel = vec4(mix(vec3(grey), color, .48 + .52 * brightness) * brightness, alpha);
}
