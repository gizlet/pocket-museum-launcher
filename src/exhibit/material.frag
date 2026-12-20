uniform sampler2D atlas;
uniform sampler2D artwork;
uniform sampler2D lettering;
uniform vec4 plastic; // rgb dye and lacquer strength
uniform mediump vec4 ambient;

in highp vec2 uv;
in mediump vec4 surface;
in mediump vec4 light;
in highp vec2 boardUV;
in mediump float brightness;
out vec4 pixel;

void main() {
    vec3 color;
    float alpha = 1.;
    float foil = .105;
    float reflection = 1. - smoothstep(.018, .148, abs(light.w));
    if (surface.w < 1.5) {
        vec4 sampleColor = texture(atlas, uv);
        vec3 raw = sampleColor.rgb;
        // Keep the warm metal contacts and gold leaf independent of the
        // shell dye. Their narrow specular response also catches the light.
        float brass = smoothstep(.085, .27, raw.r - raw.b);
        // The hard reflection across the plated fingers is narrower than
        // the softbox on the moulded plastic and independent of idle motion.
        float streak = reflection * reflection * reflection;
        foil = .052 + .35 * brass;
        float chroma = max(max(raw.r, raw.g), raw.b) - min(min(raw.r, raw.g), raw.b);
        float dye = 1. - smoothstep(.024, .095, chroma);
        color = mix(raw, raw * plastic.rgb, dye);
        if (surface.w > .5) {
            highp vec2 board = (vec2(1284., 0.) + clamp(boardUV, .01, .99) * vec2(600.,684.)) / vec2(1884., 768.);
            vec3 circuitry = texture(atlas, board).rgb;
            float density = mix(sampleColor.a, 1., surface.z);
            vec3 transmitted = circuitry * (.46 + .54 * plastic.rgb);
            color = mix(transmitted, color, density);
            brass = mix(smoothstep(.09, .39, circuitry.r - circuitry.b), brass, density);
        }
        color += vec3(.42, .38, .27) * (brass * streak);
    } else if (surface.w < 2.5) {
        // Very wide or tall scans get a restrained matte in the margins.
        // The sampled UV is clamped to the outermost texel centres on CPU.
        vec4 cover = texture(artwork, clamp(uv, 0., 1.));
        color = mix(vec3(.075, .13, .16), cover.rgb, cover.a * surface.x);
        float shade = smoothstep(.48, .86, surface.y) * surface.z;
        color = mix(color, vec3(.021,.027,.067), shade);
    } else if (surface.w > 4.5) {
        // One monochrome emboss, shaded with a periodic three-colour ramp.
        float die = texture(atlas, uv).g;
        vec3 phase = abs(fract(surface.x + vec3(0., .667, .333)) * 6. - 3.);
        vec3 spectrum = clamp(phase - 1., 0., 1.);
        color = die * (vec3(.73, .66, .42) + .50 * spectrum);
        foil = .43;
    } else {
        color = surface.rgb;
        if (surface.w < 3.5) {
            alpha = texture(lettering, uv).a;
            foil = .038;
        }
    }
    float band = abs(light.w - ambient.x);
    float sweep = ambient.w * (1. - smoothstep(.0, .115, band));
    float glint = reflection * plastic.w;
    float gloss = surface.w < 1.5 ? 1. : .49;
    color = color * light.x + gloss * (vec3(1., .90, .73) * (light.y + glint) + vec3(.72, .85, 1.) * light.z);
    color += vec3(1., .87, .56) * (sweep * foil);
    float grey = dot(color, vec3(.25, .64, .11));
    pixel = vec4(mix(vec3(grey), color, .48 + .52 * brightness) * brightness, alpha);
}
